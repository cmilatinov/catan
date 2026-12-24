//! The connection between the host and its clients, as the match sees it.

use serde::{Deserialize, Serialize};

use super::message::{ClientMessage, HostMessage};

/// One client's connection, as the host's transport numbers it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct PeerId(pub u32);

/// A player's account, the same each time they connect. Only the host's transport names
/// it, never a client's message, so no client can claim another's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AccountId(pub u64);

/// What a transport delivers. The host sees peers and their messages; a client sees the
/// host's messages. Both see the loss of the session.
#[derive(Debug, Clone, PartialEq)]
pub enum TransportEvent {
    /// A client connected to the host.
    PeerConnected { peer: PeerId },
    /// A client left or its connection timed out.
    PeerDisconnected { peer: PeerId },
    /// A client's message reached the host.
    FromPeer {
        peer: PeerId,
        /// The client's account, or `None` in a session joined by address.
        account: Option<AccountId>,
        message: ClientMessage,
    },
    /// The host's message reached a client.
    FromHost { message: HostMessage },
    /// This machine's session is gone: a client lost its connection to the host, or a host's
    /// lobby could not be opened.
    HostDisconnected,
}

/// Sends match messages between machines. A host sends to all clients or to one; a
/// client sends to the host. Delivery is reliable and in order.
pub trait Transport {
    fn send_to_host(&mut self, message: ClientMessage);
    fn send_to_all(&mut self, message: HostMessage);
    fn send_to_peer(&mut self, peer: PeerId, message: HostMessage);
    /// Everything that arrived since the last call, in arrival order.
    fn receive(&mut self) -> Vec<TransportEvent>;
}
