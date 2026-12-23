//! Online play: a lobby, then a lockstep game relayed by the host.
//!
//! Every machine runs its own [`GameState`](crate::rules::GameState) from the same seed and
//! seats. A client sends the action it wants to the host; the host checks it against its
//! own state, gives it the next sequence number and sends it to every machine, itself
//! included, and every machine applies actions in sequence order. A refused action goes
//! back to its sender only. Nothing is hidden from other machines.
//!
//! A session joined by address knows a player by name: a taken name is refused, and a
//! dropped seat goes to whoever joins with its name. Where the host's [`Transport`] gives
//! clients an [`AccountId`], the seat goes to its account, and a taken name gets a number.
//!
//! The module is free of the engine: machines talk through the [`Transport`] trait, which
//! [`MemoryNetwork`] implements in one process for tests. [`EngineTransport`], the one
//! adapter that knows the engine, implements it over the engine's network.

mod client;
mod engine;
mod host;
mod lobby;
mod match_state;
mod memory;
mod message;
mod transport;

pub use client::Client;
pub use engine::EngineTransport;
pub use host::Host;
pub use lobby::{JoinRefusal, LobbyPlayer, StartRefusal, MAX_LOBBY_PLAYERS, NAME_MAX_CHARS};
pub use match_state::{MatchState, ReplayError};
pub use memory::{MemoryNetwork, MemoryTransport};
pub use message::{
    ActionRefusal, ClientMessage, EndReason, HostMessage, Notice, Recording, Seat, SequencedAction,
    MESSAGE_MAX_CHARS,
};
pub use transport::{AccountId, PeerId, Transport, TransportEvent};

#[cfg(test)]
mod tests;
