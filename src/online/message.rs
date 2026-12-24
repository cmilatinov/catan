//! What machines send each other, and what a machine reports to its game.

use serde::{Deserialize, Serialize};

use crate::rules::{Action, Event, MapChoice, PlayerColor, PlayerId, Rejection};

use super::lobby::{JoinRefusal, LobbyPlayer};

/// The longest message a player can send to the others, in characters.
pub const MESSAGE_MAX_CHARS: usize = 200;

/// One player's place in a started match.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Seat {
    pub player: PlayerId,
    pub name: String,
    pub color: PlayerColor,
}

/// The roller's recorded dice tumble. The match relays it with the roll without reading
/// it, so other machines can replay the throw.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Recording {
    pub bytes: Vec<u8>,
}

/// An action the host accepted, with its place in the match's order.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SequencedAction {
    /// Starts at 0 and counts up by one per accepted action.
    pub sequence: u32,
    pub action: Action,
    pub recording: Option<Recording>,
}

/// Why the host refused an action.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionRefusal {
    /// The rules refused it, with the same rejection as hot-seat.
    Rules(Rejection),
    /// The action names a seat that is not the sender's.
    NotYourSeat,
    /// The sender holds no seat in the match.
    NotSeated,
    /// A seat has dropped; the match waits for it to return.
    Paused,
    /// The match has not started, or has ended.
    NotPlaying,
}

/// Why a match ended for this machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum EndReason {
    /// The host quit or could no longer be reached. On the host itself, its session is gone.
    HostLeft,
    /// This machine's game could not follow the host's: a start or a sequenced action
    /// its rules refused.
    OutOfSync,
}

/// A message from a client to the host.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum ClientMessage {
    /// Join the lobby as `name`, or rejoin a dropped seat of a started match. The host
    /// finds the seat by the client's account, or by `name` for a client without one.
    Join {
        name: String,
    },
    ChooseColor {
        color: PlayerColor,
    },
    Leave,
    RequestAction {
        action: Action,
        recording: Option<Recording>,
    },
    /// Say `text` to every player of the match.
    Say {
        text: String,
    },
}

/// A message from the host to one client or to all of them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum HostMessage {
    /// The join was accepted; the client's name in the lobby, the lobby as it now stands,
    /// and the map the match will be on.
    Joined {
        name: String,
        players: Vec<LobbyPlayer>,
        map: MapChoice,
    },
    JoinRefused {
        refusal: JoinRefusal,
    },
    LobbyUpdate {
        players: Vec<LobbyPlayer>,
        map: MapChoice,
    },
    ColorTaken {
        color: PlayerColor,
    },
    Start {
        map: MapChoice,
        seats: Vec<Seat>,
    },
    Sequenced {
        action: SequencedAction,
    },
    Refused {
        action: Action,
        refusal: ActionRefusal,
    },
    /// A rejoining client's catch-up: the name of its seat, the whole match so far and the
    /// seats still away.
    CatchUp {
        name: String,
        map: MapChoice,
        seats: Vec<Seat>,
        log: Vec<SequencedAction>,
        dropped: Vec<PlayerId>,
    },
    /// These seats dropped; the host refuses actions until they return.
    Paused {
        dropped: Vec<PlayerId>,
    },
    Resumed,
    /// `player` said `text` to everyone.
    Said {
        player: PlayerId,
        text: String,
    },
    HostLeft,
}

/// What happened on this machine, for its game to show, in order.
#[derive(Debug, Clone, PartialEq)]
pub enum Notice {
    /// The lobby or its map changed, or this client entered it.
    Lobby {
        players: Vec<LobbyPlayer>,
    },
    JoinRefused {
        refusal: JoinRefusal,
    },
    ColorTaken {
        color: PlayerColor,
    },
    Started {
        seats: Vec<Seat>,
    },
    /// A sequenced action was applied to this machine's game.
    Applied {
        action: SequencedAction,
        events: Vec<Event>,
    },
    /// This machine's own request was refused.
    Refused {
        action: Action,
        refusal: ActionRefusal,
    },
    /// This rejoining client replayed the match so far.
    CaughtUp {
        seats: Vec<Seat>,
    },
    Paused {
        dropped: Vec<PlayerId>,
    },
    Resumed,
    /// `player` said `text` to everyone.
    Said {
        player: PlayerId,
        text: String,
    },
    Ended {
        reason: EndReason,
    },
}
