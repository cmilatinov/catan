//! The controller's online game: it opens or joins a lobby, starts the match once enough
//! players are in when asked to, and says what the lobby shows, what the players wait for
//! or why the game is over.

use std::net::SocketAddr;
use std::time::Duration;

use calyx_engine::net::Network;
use calyx_engine::steam::{LobbyId, Steam};

use crate::online_session::{
    shared_address, Ending, Launch, OnlineEvent, OnlineSession, OpenError, Opening,
};
use crate::rules::{GameState, MapChoice, PlayerColor, PlayerId};

use super::front::{LobbyView, Sharing};
use super::local_seat::LocalSeat;
use super::moves::Move;
use super::screens::player_label;

/// The online game of this machine, if it has one.
#[derive(Default)]
pub(super) struct OnlineGame {
    session: Option<OnlineSession>,
    /// How the session was opened.
    opening: Option<Opening>,
    /// The address friends join at, on a host that opened one.
    shared: Option<SocketAddr>,
    /// The Steam lobby of the session, once Steam opened it.
    pub(super) steam_lobby: Option<LobbyId>,
    /// Whether the environment's launch was already taken up, so leaving its game leads to
    /// the menu.
    launched: bool,
    /// The number of players at which this host starts the match by itself.
    start_at: Option<u32>,
    /// Why no game could be opened or shown.
    problem: Option<String>,
}

/// An opening that got no lobby.
pub(super) struct FailedOpening {
    pub(super) opening: Opening,
    pub(super) problem: String,
}

/// Why an online game cannot go on now, for the player to read.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct OnlineNote {
    pub(super) title: &'static str,
    pub(super) line: String,
    pub(super) stop: Stop,
}

/// Whether a stopped online game can go on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Stop {
    /// The game goes on once the dropped players are back.
    Paused,
    /// The game is over on this machine, or never began.
    Over,
}

impl OnlineGame {
    /// The game over `session`, opened as `opening`, instead of one from the environment.
    #[cfg(test)]
    pub(super) fn over(session: OnlineSession, opening: Opening) -> Self {
        Self {
            session: Some(session),
            opening: Some(opening),
            launched: true,
            ..Self::default()
        }
    }

    /// The game the environment asks for, on the first call only.
    pub(super) fn environment_launch(&mut self) -> Option<Launch> {
        if std::mem::replace(&mut self.launched, true) {
            return None;
        }
        Launch::from_environment().unwrap_or_else(|error| {
            self.fail(error.to_string());
            None
        })
    }

    /// Opens the lobby `launch` asks for, for a match on `map`, or starts to join it.
    pub(super) fn open(
        &mut self,
        launch: &Launch,
        network: &mut Network,
        steam: &mut Steam,
        map: MapChoice,
    ) -> Result<(), OpenError> {
        self.session = Some(launch.open(network, steam, map)?);
        self.opening = Some(launch.opening.clone());
        self.shared = network.host_addr().map(shared_address);
        self.steam_lobby = None;
        self.start_at = launch.start_at;
        Ok(())
    }

    /// Returns what the match did since the last call. Call it once a frame, with
    /// the time since the last frame.
    pub(super) fn update(&mut self, network: &mut Network, elapsed: Duration) -> Vec<OnlineEvent> {
        let Some(session) = &mut self.session else {
            return Vec::new();
        };
        let was_over = session.ending().is_some();
        let events = session.update(network, elapsed);
        self.steam_lobby = self.steam_lobby.or(network.lobby());
        if let (false, Some(ending)) = (was_over, session.ending()) {
            eprintln!("Catan online game over: {ending}");
        }
        self.start_when_full();
        events
    }

    /// Shows and logs `problem`, which keeps the online game from going on.
    pub(super) fn fail(&mut self, problem: String) {
        eprintln!("Catan online game failed: {problem}");
        self.problem = Some(problem);
    }

    fn start_when_full(&mut self) {
        let (Some(session), Some(count)) = (&self.session, self.start_at) else {
            return;
        };
        let players = session.lobby().map_or(0, |players| players.len());
        if !session.is_host() || players < count as usize {
            return;
        }
        self.start_at = None;
        self.start();
    }

    /// Starts the match with the players in this host's lobby.
    pub(super) fn start(&mut self) {
        let Some(session) = &mut self.session else {
            return;
        };
        if let Err(refusal) = session.start() {
            eprintln!("Catan could not start the online game: {refusal:?}");
        }
    }

    /// The map of the lobby, while this machine is in one that goes on.
    pub(super) fn lobby_map(&self) -> Option<MapChoice> {
        let session = self.session.as_ref()?;
        session.lobby_map().filter(|_| session.ending().is_none())
    }

    pub(super) fn choose_map(&mut self, map: MapChoice) {
        if let Some(session) = &mut self.session {
            session.choose_map(map);
        }
    }

    pub(super) fn choose_color(&mut self, color: PlayerColor) {
        if let Some(session) = &mut self.session {
            session.choose_color(color);
        }
    }

    /// What the lobby screen shows, until the game starts or the session ends.
    pub(super) fn lobby(&self) -> Option<LobbyView> {
        let session = self.session.as_ref()?;
        if session.ending().is_some() || session.match_state().is_some() {
            return None;
        }
        let opening = self.opening.as_ref()?;
        let in_lobby = session.lobby().zip(session.lobby_player());
        let Some(((players, own), map)) = in_lobby.zip(session.lobby_map()) else {
            let host = match opening {
                Opening::Join { address } => address.to_string(),
                Opening::JoinSteam { request } => request.friend_name.clone(),
                // A host is in its own lobby from the start.
                Opening::Host { .. } | Opening::HostSteam => return None,
            };
            return Some(LobbyView::Joining { host });
        };
        Some(LobbyView::Open {
            players,
            own,
            style: map.style,
            sharing: match opening {
                Opening::Host { .. } => self.shared.map(|address| Sharing::Address { address }),
                Opening::HostSteam => Some(Sharing::Steam {
                    open: self.steam_lobby.is_some(),
                }),
                Opening::Join { .. } | Opening::JoinSteam { .. } => None,
            },
        })
    }

    /// Opens Steam's dialog to invite friends to the lobby.
    pub(super) fn invite_friends(&self, steam: &Steam) {
        if let Some(lobby) = self.steam_lobby {
            steam.open_invite_dialog(lobby);
        }
    }

    /// Whether the players of the lobby started the match and it goes on.
    pub(super) fn match_started(&self) -> bool {
        let session = self.session.as_ref();
        session.is_some_and(|session| session.ending().is_none() && session.match_state().is_some())
    }

    /// This machine's seat in the match, once it started.
    pub(super) fn seat(&self) -> Option<LocalSeat> {
        self.session.as_ref()?.seat().map(LocalSeat::Fixed)
    }

    /// Whether this machine is in the Steam `lobby` or on its way there. A session that is over
    /// does not count.
    pub(super) fn in_steam_lobby(&self, lobby: LobbyId) -> bool {
        let goes_on = |session: &OnlineSession| session.ending().is_none();
        let joins = match &self.opening {
            Some(Opening::JoinSteam { request }) => request.lobby == lobby,
            _ => false,
        };
        self.problem.is_none()
            && self.session.as_ref().is_some_and(goes_on)
            && (joins || self.steam_lobby == Some(lobby))
    }

    /// Whether this machine hosts the online game.
    pub(super) fn is_host(&self) -> bool {
        self.session.as_ref().is_some_and(OnlineSession::is_host)
    }

    /// Why the lobby this machine was opening or joining never came, once: it leaves no
    /// session.
    pub(super) fn take_failed_opening(&mut self, network: &mut Network) -> Option<FailedOpening> {
        let ending = self.session.as_ref()?.ending()?;
        match ending {
            Ending::Unreachable { .. }
            | Ending::LobbyUnreachable
            | Ending::LobbyNotOpened
            | Ending::Refused { .. } => {}
            Ending::HostLeft | Ending::OutOfSync => return None,
        }
        let opening = self.opening.take()?;
        self.leave(network);
        Some(FailedOpening {
            opening,
            problem: ending.to_string(),
        })
    }

    /// Asks the host for the local player's `next` move.
    pub(super) fn request(&mut self, next: Move) -> bool {
        self.session
            .as_mut()
            .is_some_and(|session| session.request(next.action, next.recording))
    }

    /// Sends `message` to every player of the match.
    pub(super) fn say(&mut self, message: String) {
        if let Some(session) = &mut self.session {
            session.say(message);
        }
    }

    /// Leaves the online game, and returns whether there was one.
    pub(super) fn leave(&mut self, network: &mut Network) -> bool {
        self.opening = None;
        self.shared = None;
        self.steam_lobby = None;
        self.start_at = None;
        let failed = self.problem.take().is_some();
        let Some(session) = self.session.take() else {
            return failed;
        };
        session.leave(network);
        true
    }

    /// What keeps the game shown as `game` from going on, if anything.
    pub(super) fn note(&self, game: Option<&GameState>) -> Option<OnlineNote> {
        if let Some(problem) = &self.problem {
            return Some(OnlineNote {
                title: "Online game failed",
                line: problem.clone(),
                stop: Stop::Over,
            });
        }
        let session = self.session.as_ref()?;
        if let Some(ending) = session.ending() {
            return Some(OnlineNote {
                title: "Online game over",
                line: ending.to_string(),
                stop: Stop::Over,
            });
        }
        let over_steam = matches!(
            self.opening,
            Some(Opening::HostSteam | Opening::JoinSteam { .. })
        );
        paused_note(game?, &session.dropped(), over_steam)
    }
}

/// Names the `dropped` players the game waits for, if any, and how they come back to a game
/// `over_steam`.
fn paused_note(game: &GameState, dropped: &[PlayerId], over_steam: bool) -> Option<OnlineNote> {
    let names: Vec<_> = dropped
        .iter()
        .map(|&player| player_label(game, player))
        .collect();
    let names = names.join(", ");
    (!dropped.is_empty()).then(|| OnlineNote {
        title: "Game paused",
        line: if over_steam {
            format!("Waiting for {names}, who can rejoin through Steam")
        } else {
            format!("Waiting for {names} to rejoin")
        },
        stop: Stop::Paused,
    })
}

#[cfg(test)]
mod tests;
