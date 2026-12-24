//! The match's [`Transport`] over the engine's network: a host and its clients in
//! separate processes, over UDP or Steam.
//!
//! The match runs inside a frame while the engine's [`Network`] lives in the game's
//! resources, so the transport keeps its own queues and the game calls
//! [`EngineTransport::exchange`] once a frame, before it updates the match, to move
//! messages and connection changes between the two.

use std::collections::BTreeMap;

use calyx_engine::net::{NetEvent, NetMessage, Network, Relay};
use calyx_engine::utils::TypeUuid;
use serde::{Deserialize, Serialize};

use super::message::{ClientMessage, HostMessage};
use super::transport::{AccountId, PeerId, Transport, TransportEvent};

/// The engine's id for a peer of a session.
type ClientId = u64;

/// A client's message on the wire, to the host only.
#[derive(Debug, Serialize, Deserialize, TypeUuid)]
#[uuid = "b6f3d0a2-6c1e-4f57-9a8d-3e2b5c7f1a40"]
struct ToHost {
    message: ClientMessage,
}

impl NetMessage for ToHost {
    fn relay(&self) -> Relay {
        Relay::ToHost
    }
}

/// The host's message on the wire, to every client or, sent with
/// [`Network::send_via`], to one.
#[derive(Debug, Serialize, Deserialize, TypeUuid)]
#[uuid = "4a91c7e5-2d3b-4b8f-8e6a-9f0c1d2e3b51"]
struct FromHost {
    message: HostMessage,
}

impl NetMessage for FromHost {
    fn relay(&self) -> Relay {
        Relay::ToAll
    }
}

/// A message the match sent, waiting for the next [`EngineTransport::exchange`].
#[derive(Debug)]
enum Outgoing {
    ToHost { message: ClientMessage },
    ToAll { message: HostMessage },
    ToPeer { peer: PeerId, message: HostMessage },
}

/// The match's end of the engine's network, for a host or a client. Which one it is
/// follows from the [`Network`]: hosting, or connecting to a host.
#[derive(Debug, Default)]
pub struct EngineTransport {
    outbox: Vec<Outgoing>,
    inbox: Vec<TransportEvent>,
    peers: PeerIds,
    /// Whether the engine's client ids are the players' Steam accounts. Over an address they
    /// are random for each connection.
    ids_are_accounts: bool,
}

/// The host's numbering of its clients: the engine's 64-bit client ids, as the
/// match's small peer ids, counted up from 0 and never reused.
#[derive(Debug, Default)]
struct PeerIds {
    by_client: BTreeMap<ClientId, PeerId>,
    next: u32,
}

impl PeerIds {
    /// The peer id of `client`, numbering it if it is new.
    fn peer(&mut self, client: ClientId) -> PeerId {
        let next = &mut self.next;
        *self.by_client.entry(client).or_insert_with(|| {
            let peer = PeerId(*next);
            *next += 1;
            peer
        })
    }

    /// Forgets `client`, returning the peer id it had.
    fn remove(&mut self, client: ClientId) -> Option<PeerId> {
        self.by_client.remove(&client)
    }

    fn client(&self, peer: PeerId) -> Option<ClientId> {
        self.by_client
            .iter()
            .find(|(_, &id)| id == peer)
            .map(|(&client, _)| client)
    }
}

impl EngineTransport {
    pub fn new() -> Self {
        Self::default()
    }

    /// The transport of a Steam session, where the host knows each client's account.
    pub fn over_steam() -> Self {
        Self {
            ids_are_accounts: true,
            ..Self::default()
        }
    }

    /// Sends what the match sent since the last call through `network`, and takes what
    /// `network` delivered for the match's next update. Call it once a frame.
    ///
    /// Messages wait here until `network` hosts or has joined a session, so a client may
    /// join before its connection completes.
    ///
    /// A host whose Steam lobby could not be opened no longer hosts when the engine reports
    /// it, so it takes the loss of its session as a client does.
    pub fn exchange(&mut self, network: &mut Network) {
        if network.local_id().is_some() {
            self.send(network);
        }
        if network.is_host() {
            self.receive_as_host(network);
        } else {
            self.receive_as_client(network);
        }
    }

    fn send(&mut self, network: &mut Network) {
        for outgoing in std::mem::take(&mut self.outbox) {
            match outgoing {
                Outgoing::ToHost { message } => {
                    network.send(ToHost { message });
                }
                Outgoing::ToAll { message } => {
                    network.send(FromHost { message });
                }
                Outgoing::ToPeer { peer, message } => {
                    if let Some(client) = self.peers.client(peer) {
                        network.send_via(Relay::ToPeer(client), FromHost { message });
                    }
                }
            }
        }
    }

    /// Takes the clients' messages before the connection changes, so a client's last
    /// messages reach the match before its departure.
    fn receive_as_host(&mut self, network: &mut Network) {
        for (client, ToHost { message }) in network.receive::<ToHost>() {
            let peer = self.peers.peer(client);
            self.inbox.push(TransportEvent::FromPeer {
                peer,
                account: self.ids_are_accounts.then_some(AccountId(client)),
                message,
            });
        }
        for event in network.take_events() {
            if let Some(event) = self.host_event(event) {
                self.inbox.push(event);
            }
        }
    }

    fn host_event(&mut self, event: NetEvent) -> Option<TransportEvent> {
        match event {
            NetEvent::PeerConnected { peer } => Some(TransportEvent::PeerConnected {
                peer: self.peers.peer(peer),
            }),
            NetEvent::PeerDisconnected { peer } => self
                .peers
                .remove(peer)
                .map(|peer| TransportEvent::PeerDisconnected { peer }),
            NetEvent::Disconnected => Some(TransportEvent::HostDisconnected),
            NetEvent::Connected => None,
        }
    }

    fn receive_as_client(&mut self, network: &mut Network) {
        for (_, FromHost { message }) in network.receive::<FromHost>() {
            self.inbox.push(TransportEvent::FromHost { message });
        }
        let disconnected = network
            .take_events()
            .into_iter()
            .any(|event| event == NetEvent::Disconnected);
        if disconnected {
            self.inbox.push(TransportEvent::HostDisconnected);
        }
    }
}

impl Transport for EngineTransport {
    fn send_to_host(&mut self, message: ClientMessage) {
        self.outbox.push(Outgoing::ToHost { message });
    }

    fn send_to_all(&mut self, message: HostMessage) {
        self.outbox.push(Outgoing::ToAll { message });
    }

    fn send_to_peer(&mut self, peer: PeerId, message: HostMessage) {
        self.outbox.push(Outgoing::ToPeer { peer, message });
    }

    fn receive(&mut self) -> Vec<TransportEvent> {
        std::mem::take(&mut self.inbox)
    }
}

#[cfg(test)]
mod tests;
