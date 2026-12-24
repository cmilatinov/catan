//! One machine's part in an online game: the engine's network, the match running over it
//! and the seat this machine plays.
//!
//! [`OnlineSession::host`] and [`OnlineSession::join`] open a session over an address, and
//! [`OnlineSession::host_steam`] and [`OnlineSession::join_steam`] one between Steam friends.
//! The game then calls
//! [`OnlineSession::update`] once a frame and carries out the [`OnlineEvent`]s it returns.
//! Actions go out through [`OnlineSession::request`] and come back as events on every
//! machine, this one included. [`Launch`] opens a session from environment variables.

use std::fmt;
use std::io;
use std::net::SocketAddr;
use std::time::Duration;

use calyx_engine::net::Network;
use calyx_engine::steam::{LobbyId, Steam};

use crate::online::{
    ActionRefusal, Client, EndReason, EngineTransport, Host, JoinRefusal, LobbyPlayer, MatchState,
    Notice, Recording, StartRefusal, MAX_LOBBY_PLAYERS,
};
use crate::rules::{Action, GameState, MapChoice, PlayerColor, PlayerId};

mod launch;
mod shared_address;

pub use launch::{parse_address, Launch, LaunchError, Opening, DEFAULT_PORT};
pub use shared_address::shared_address;

/// How long a join waits for a host before it gives up. The network itself takes 15 seconds
/// or more to give up on one connection.
const JOIN_PATIENCE: Duration = Duration::from_secs(8);
/// The most one frame counts towards [`JOIN_PATIENCE`]: a frame that loads the scene can
/// take longer than the whole wait, and no answer is read during it.
const LONGEST_WAITING_FRAME: Duration = Duration::from_millis(250);

/// A hosted or joined session, from its lobby until it ends or this machine leaves.
pub struct OnlineSession {
    machine: Machine,
    /// Whether this machine was ever in the lobby or the match, so losing the connection
    /// means the host left rather than that the join goes on.
    joined: bool,
    /// How long this machine has waited for the host to answer its join.
    waited: Duration,
    /// Whether the host still has to answer this machine's last request.
    awaiting: bool,
    ending: Option<Ending>,
}

enum Machine {
    Host(Host<EngineTransport>),
    Client {
        client: Client<EngineTransport>,
        /// Where to connect again while the host has not answered, or `None` in a Steam
        /// session, where the engine tries again by itself.
        address: Option<SocketAddr>,
    },
}

/// What happened in the session since the last update, for the game to carry out in order.
#[derive(Debug, Clone, PartialEq)]
pub enum OnlineEvent {
    /// The match began for this machine, which plays `seat`. `game` is where it takes over:
    /// a new game, or the game so far for a player who rejoined.
    Began {
        game: Box<GameState>,
        seat: PlayerId,
    },
    /// The next action of the match, with the dice tumble that decided it for a roll.
    Applied {
        action: Action,
        recording: Option<Recording>,
    },
    /// The host refused this machine's request.
    Refused {
        action: Action,
        refusal: ActionRefusal,
    },
    /// `player` said `text` to everyone.
    Said { player: PlayerId, text: String },
    /// Another player already has the color this machine asked for.
    ColorTaken { color: PlayerColor },
}

/// Why a session is over.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ending {
    /// Nothing answered as a host at `address`.
    Unreachable { address: SocketAddr },
    /// This machine did not get into the friend's Steam lobby: it was full or gone, or its
    /// host did not answer. The engine does not say which.
    LobbyUnreachable,
    /// Steam could not open this host's lobby.
    LobbyNotOpened,
    /// The host refused the join.
    Refused { refusal: JoinRefusal },
    /// The host quit or could no longer be reached.
    HostLeft,
    /// This machine's game could not follow the host's.
    OutOfSync,
}

impl fmt::Display for Ending {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Unreachable { address } => write!(f, "Could not reach a host at {address}."),
            Self::LobbyUnreachable => write!(
                f,
                "Could not join the lobby. It may be full, closed or out of reach."
            ),
            Self::LobbyNotOpened => write!(f, "Steam could not open a lobby. Try again."),
            Self::Refused { refusal } => match refusal {
                JoinRefusal::EmptyName => write!(f, "The host needs a name to join."),
                JoinRefusal::NameTaken => write!(f, "Someone in the lobby already has that name."),
                JoinRefusal::LobbyFull => {
                    write!(f, "The lobby is full: a game takes {MAX_LOBBY_PLAYERS}.")
                }
                JoinRefusal::GameStarted => write!(f, "The game has already started."),
                // The host takes 15 seconds to notice a connection that was lost.
                JoinRefusal::SeatHeld => {
                    write!(f, "That seat is still connected. Try again in 15 seconds.")
                }
            },
            Self::HostLeft => write!(f, "The host left or the connection was lost."),
            Self::OutOfSync => write!(f, "This game no longer matches the host's."),
        }
    }
}

/// Why a session could not be opened.
#[derive(Debug)]
pub enum OpenError {
    /// The socket could not be bound.
    Socket {
        address: SocketAddr,
        cause: OpenCause,
    },
    /// Steam is unavailable or refused.
    Steam { cause: OpenCause },
}

type OpenCause = Box<dyn std::error::Error + Send + Sync>;

/// Whether `cause` is that another program, such as a second host, already has the port.
fn port_in_use(cause: &OpenCause) -> bool {
    // The network boxes a host's socket error once more than a client's.
    let boxed = cause.downcast_ref::<Box<io::Error>>();
    let error = boxed.map(|error| &**error).or_else(|| cause.downcast_ref());
    error.is_some_and(|error: &io::Error| error.kind() == io::ErrorKind::AddrInUse)
}

impl fmt::Display for OpenError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Socket { address, cause } if port_in_use(cause) => {
                let port = address.port();
                write!(f, "Port {port} is already in use on this machine.")
            }
            Self::Socket { address, cause } => {
                write!(f, "Could not open a connection for {address}: {cause}")
            }
            Self::Steam { cause } => write!(f, "Could not play over Steam: {cause}."),
        }
    }
}

impl std::error::Error for OpenError {}

impl OnlineSession {
    /// Opens a lobby on `address` for a match on `map`, with this machine in it as `name`,
    /// replacing any earlier session of `network`.
    pub fn host(
        network: &mut Network,
        address: SocketAddr,
        name: String,
        map: MapChoice,
    ) -> Result<Self, OpenError> {
        *network = Network::default();
        network
            .host(address)
            .map_err(|cause| OpenError::Socket { address, cause })?;
        Ok(Self::new(Machine::Host(Host::open(
            EngineTransport::new(),
            name,
            map,
        ))))
    }

    /// Asks the host at `address` to join as `name`, or to rejoin the dropped seat with
    /// that name, replacing any earlier session of `network`. A host that never answers
    /// shows up as [`Ending::Unreachable`] after 8 seconds of frames.
    pub fn join(
        network: &mut Network,
        address: SocketAddr,
        name: String,
    ) -> Result<Self, OpenError> {
        let client = Self::connect(network, address, name)?;
        let address = Some(address);
        Ok(Self::new(Machine::Client { client, address }))
    }

    /// Opens a Steam lobby for the player's friends and a match on `map`, with this machine
    /// in it as `name`, replacing any earlier session of `network`. The lobby is ready for
    /// invites once [`Network::lobby`] has it. If Steam cannot open it, that shows up as
    /// [`Ending::LobbyNotOpened`].
    pub fn host_steam(
        network: &mut Network,
        steam: &Steam,
        name: String,
        map: MapChoice,
    ) -> Result<Self, OpenError> {
        network
            .host_steam(steam, MAX_LOBBY_PLAYERS as u32)
            .map_err(|cause| OpenError::Steam { cause })?;
        Ok(Self::steam_host(name, map))
    }

    /// Joins the match in a friend's Steam `lobby` as `name`, or rejoins this account's
    /// dropped seat, replacing any earlier session of `network`. A join that fails shows up as
    /// [`Ending::LobbyUnreachable`].
    pub fn join_steam(
        network: &mut Network,
        steam: &mut Steam,
        lobby: LobbyId,
        name: String,
    ) -> Result<Self, OpenError> {
        network
            .join_steam(steam, lobby)
            .map_err(|cause| OpenError::Steam { cause })?;
        Ok(Self::steam_guest(name))
    }

    /// The host's session over a network that opened a Steam lobby.
    pub(crate) fn steam_host(name: String, map: MapChoice) -> Self {
        let host = Host::open(EngineTransport::over_steam(), name, map);
        Self::new(Machine::Host(host))
    }

    /// A guest's session over a network that is joining a Steam lobby.
    pub(crate) fn steam_guest(name: String) -> Self {
        Self::new(Machine::Client {
            client: Client::join(EngineTransport::over_steam(), name),
            address: None,
        })
    }

    fn connect(
        network: &mut Network,
        address: SocketAddr,
        name: String,
    ) -> Result<Client<EngineTransport>, OpenError> {
        *network = Network::default();
        network
            .connect(address)
            .map_err(|cause| OpenError::Socket { address, cause })?;
        Ok(Client::join(EngineTransport::new(), name))
    }

    fn new(machine: Machine) -> Self {
        Self {
            machine,
            joined: false,
            waited: Duration::ZERO,
            awaiting: false,
            ending: None,
        }
    }

    /// Moves messages between the match and `network`, and returns what happened. Call it
    /// once a frame, with the time since the last frame.
    pub fn update(&mut self, network: &mut Network, elapsed: Duration) -> Vec<OnlineEvent> {
        if !self.joined && self.ending.is_none() {
            self.keep_joining(network, elapsed);
        }
        let notices = match &mut self.machine {
            Machine::Host(host) => {
                host.transport_mut().exchange(network);
                host.update()
            }
            Machine::Client { client, .. } => {
                client.transport_mut().exchange(network);
                client.update()
            }
        };
        let mut applied_later = notices
            .iter()
            .filter(|notice| matches!(notice, Notice::Applied { .. }))
            .count();
        let mut events = Vec::new();
        for notice in notices {
            if matches!(notice, Notice::Applied { .. }) {
                applied_later -= 1;
            }
            events.extend(self.event(notice, applied_later));
        }
        events
    }

    /// Connects again when the connection was lost before the host answered, as when a long
    /// first frame outlasts it, and gives up once the host had its time to answer.
    fn keep_joining(&mut self, network: &mut Network, elapsed: Duration) {
        let Machine::Client {
            client,
            address: Some(address),
        } = &mut self.machine
        else {
            return;
        };
        self.waited += elapsed.min(LONGEST_WAITING_FRAME);
        if self.waited >= JOIN_PATIENCE && !network.is_connected() {
            *network = Network::default();
            self.ending = Some(Ending::Unreachable { address: *address });
        } else if client.has_ended() {
            match Self::connect(network, *address, client.name().to_owned()) {
                Ok(again) => *client = again,
                Err(error) => eprintln!("{error}"),
            }
        }
    }

    /// `notice` as an event for the game, with `applied_later` actions applied after it in
    /// the same update.
    fn event(&mut self, notice: Notice, applied_later: usize) -> Option<OnlineEvent> {
        match notice {
            Notice::Lobby { .. } => {
                self.joined = true;
                None
            }
            Notice::Started { .. } | Notice::CaughtUp { .. } => {
                self.joined = true;
                self.began(applied_later)
            }
            Notice::Applied { action, .. } => {
                if Some(action.action.player) == self.seat() {
                    self.awaiting = false;
                }
                Some(OnlineEvent::Applied {
                    action: action.action,
                    recording: action.recording,
                })
            }
            Notice::Refused { action, refusal } => {
                self.awaiting = false;
                Some(OnlineEvent::Refused { action, refusal })
            }
            Notice::ColorTaken { color } => Some(OnlineEvent::ColorTaken { color }),
            Notice::Said { player, text } => Some(OnlineEvent::Said { player, text }),
            Notice::JoinRefused { refusal } => {
                self.ending = Some(Ending::Refused { refusal });
                None
            }
            Notice::Ended { reason } => {
                self.ending = self.ending_for(reason);
                None
            }
            Notice::Paused { .. } | Notice::Resumed => None,
        }
    }

    /// The match as it stood before its last `applied_later` actions, which the game gets
    /// as events of their own.
    fn began(&self, applied_later: usize) -> Option<OnlineEvent> {
        let state = self.match_state()?;
        let mut log = state.log().to_vec();
        log.truncate(log.len() - applied_later);
        let before = MatchState::replay(state.map(), state.seats().to_vec(), log).ok()?;
        Some(OnlineEvent::Began {
            game: Box::new(before.game().clone()),
            seat: self.seat()?,
        })
    }

    /// The ending `reason` stands for, or `None` for a connection to an address lost before
    /// the host answered, which [`Self::keep_joining`] replaces.
    fn ending_for(&self, reason: EndReason) -> Option<Ending> {
        match (reason, &self.machine) {
            (EndReason::OutOfSync, _) => Some(Ending::OutOfSync),
            (EndReason::HostLeft, Machine::Host(_)) => Some(Ending::LobbyNotOpened),
            (EndReason::HostLeft, Machine::Client { .. }) if self.joined => Some(Ending::HostLeft),
            (EndReason::HostLeft, Machine::Client { address, .. }) => {
                address.is_none().then_some(Ending::LobbyUnreachable)
            }
        }
    }

    /// The lobby's players in join order, while this machine is in the lobby.
    pub fn lobby(&self) -> Option<Vec<LobbyPlayer>> {
        match &self.machine {
            Machine::Host(host) => host.lobby(),
            Machine::Client { client, .. } => client.lobby().map(<[_]>::to_vec),
        }
    }

    /// The map the match will be on, while this machine is in the lobby.
    pub fn lobby_map(&self) -> Option<MapChoice> {
        match &self.machine {
            Machine::Host(host) => host.lobby_map(),
            Machine::Client { client, .. } => client.lobby_map(),
        }
    }

    /// This machine's own player, while it is in the lobby.
    pub fn lobby_player(&self) -> Option<LobbyPlayer> {
        let mut players = self.lobby()?.into_iter();
        match &self.machine {
            Machine::Host(_) => players.next(),
            Machine::Client { client, .. } => players.find(|player| player.name == client.name()),
        }
    }

    /// The match, from its start until it ends.
    pub fn match_state(&self) -> Option<&MatchState> {
        match &self.machine {
            Machine::Host(host) => host.match_state(),
            Machine::Client { client, .. } => client.match_state(),
        }
    }

    /// The seat this machine plays in the started match.
    pub fn seat(&self) -> Option<PlayerId> {
        match &self.machine {
            Machine::Host(host) => host.seat(),
            Machine::Client { client, .. } => client.seat(),
        }
    }

    /// The seats that dropped: the host refuses actions until they return.
    pub fn dropped(&self) -> Vec<PlayerId> {
        match &self.machine {
            Machine::Host(host) => host.dropped(),
            Machine::Client { client, .. } => client.dropped().to_vec(),
        }
    }

    /// Why the session is over, once it is.
    pub fn ending(&self) -> Option<Ending> {
        self.ending
    }

    pub fn is_host(&self) -> bool {
        matches!(self.machine, Machine::Host(_))
    }

    /// Asks for `color` in the lobby.
    pub fn choose_color(&mut self, color: PlayerColor) {
        match &mut self.machine {
            Machine::Host(host) => host.choose_color(color),
            Machine::Client { client, .. } => client.choose_color(color),
        }
    }

    /// Has the match start on `map`. Only the host chooses it.
    pub fn choose_map(&mut self, map: MapChoice) {
        if let Machine::Host(host) = &mut self.machine {
            host.choose_map(map);
        }
    }

    /// Starts the match on the lobby's map. Only the host is in a lobby it can start.
    pub fn start(&mut self) -> Result<(), StartRefusal> {
        match &mut self.machine {
            Machine::Host(host) => host.start(),
            Machine::Client { .. } => Err(StartRefusal::NotInLobby),
        }
    }

    /// Asks the host for `action`, with the dice tumble that decided it for a roll. The
    /// answer comes back as an event; until then further requests are dropped, so a
    /// double click asks once.
    pub fn request(&mut self, action: Action, recording: Option<Recording>) -> bool {
        if self.awaiting || self.ending.is_some() {
            return false;
        }
        self.awaiting = true;
        match &mut self.machine {
            Machine::Host(host) => host.request_action(action, recording),
            Machine::Client { client, .. } => client.request_action(action, recording),
        }
        true
    }

    /// Says `text` to every player of the match. It comes back as an event on every machine,
    /// this one included.
    pub fn say(&mut self, text: String) {
        match &mut self.machine {
            Machine::Host(host) => host.say(text),
            Machine::Client { client, .. } => client.say(text),
        }
    }

    /// Leaves the lobby or the match and closes the connection: a host ends it for
    /// everyone, and a client's seat drops until someone rejoins it.
    pub fn leave(self, network: &mut Network) {
        *network = Network::default();
    }
}

#[cfg(test)]
mod tests;
