//! A transport that runs a host and its clients in one process, for tests.

use std::cell::RefCell;
use std::collections::{BTreeMap, VecDeque};
use std::rc::Rc;

use super::message::{ClientMessage, HostMessage};
use super::transport::{AccountId, PeerId, Transport, TransportEvent};

/// The shared queues between one host and its clients. Clone it to hand it around.
#[derive(Debug, Clone, Default)]
pub struct MemoryNetwork {
    hub: Rc<RefCell<Hub>>,
}

#[derive(Debug, Default)]
struct Hub {
    host_inbox: VecDeque<TransportEvent>,
    peers: BTreeMap<PeerId, VecDeque<TransportEvent>>,
    next_peer: u32,
}

/// Which end of the network a [`MemoryTransport`] is.
#[derive(Debug, Clone, Copy)]
enum End {
    Host,
    Peer {
        peer: PeerId,
        account: Option<AccountId>,
    },
}

/// One machine's end of a [`MemoryNetwork`].
#[derive(Debug)]
pub struct MemoryTransport {
    hub: Rc<RefCell<Hub>>,
    end: End,
}

impl MemoryNetwork {
    pub fn new() -> Self {
        Self::default()
    }

    /// The host's end. A network has one host.
    pub fn host(&self) -> MemoryTransport {
        MemoryTransport {
            hub: Rc::clone(&self.hub),
            end: End::Host,
        }
    }

    /// Connects a new client without an account and returns its end.
    pub fn connect(&self) -> MemoryTransport {
        self.connect_client(None)
    }

    /// Connects a new client with `account` and returns its end.
    pub fn connect_as(&self, account: AccountId) -> MemoryTransport {
        self.connect_client(Some(account))
    }

    fn connect_client(&self, account: Option<AccountId>) -> MemoryTransport {
        let mut hub = self.hub.borrow_mut();
        let peer = PeerId(hub.next_peer);
        hub.next_peer += 1;
        hub.peers.insert(peer, VecDeque::new());
        hub.host_inbox
            .push_back(TransportEvent::PeerConnected { peer });
        MemoryTransport {
            hub: Rc::clone(&self.hub),
            end: End::Peer { peer, account },
        }
    }

    /// Cuts a client's connection, as a time-out would: the host sees it disconnect and
    /// nothing more reaches or leaves it.
    pub fn time_out(&self, peer: PeerId) {
        let mut hub = self.hub.borrow_mut();
        if hub.peers.remove(&peer).is_some() {
            hub.host_inbox
                .push_back(TransportEvent::PeerDisconnected { peer });
        }
    }

    /// Cuts the host off: every client loses its connection.
    pub fn close_host(&self) {
        let mut hub = self.hub.borrow_mut();
        for inbox in hub.peers.values_mut() {
            inbox.push_back(TransportEvent::HostDisconnected);
        }
    }
}

impl MemoryTransport {
    /// This client's peer id, or `None` for the host.
    pub fn peer(&self) -> Option<PeerId> {
        match self.end {
            End::Host => None,
            End::Peer { peer, .. } => Some(peer),
        }
    }
}

impl Transport for MemoryTransport {
    fn send_to_host(&mut self, message: ClientMessage) {
        let End::Peer { peer, account } = self.end else {
            return;
        };
        let mut hub = self.hub.borrow_mut();
        if hub.peers.contains_key(&peer) {
            hub.host_inbox.push_back(TransportEvent::FromPeer {
                peer,
                account,
                message,
            });
        }
    }

    fn send_to_all(&mut self, message: HostMessage) {
        let mut hub = self.hub.borrow_mut();
        for inbox in hub.peers.values_mut() {
            inbox.push_back(TransportEvent::FromHost {
                message: message.clone(),
            });
        }
    }

    fn send_to_peer(&mut self, peer: PeerId, message: HostMessage) {
        if let Some(inbox) = self.hub.borrow_mut().peers.get_mut(&peer) {
            inbox.push_back(TransportEvent::FromHost { message });
        }
    }

    fn receive(&mut self) -> Vec<TransportEvent> {
        let mut hub = self.hub.borrow_mut();
        let inbox = match self.end {
            End::Host => Some(&mut hub.host_inbox),
            End::Peer { peer, .. } => hub.peers.get_mut(&peer),
        };
        inbox
            .map(|inbox| inbox.drain(..).collect())
            .unwrap_or_default()
    }
}
