//! The controller's online game: it opens one from the environment, starts the match once
//! enough players are in, and says what the players wait for or why the game is over.

use std::time::Duration;

use calyx_engine::net::Network;

use crate::online_session::{Ending, Launch, OnlineEvent, OnlineSession};
use crate::rules::{GameState, PlayerId};

use super::moves::Move;
use super::randomness;

/// The online game of this machine, if it has one.
#[derive(Default)]
pub(super) struct OnlineGame {
    session: Option<OnlineSession>,
    /// Whether the environment's launch was already taken up, so leaving its game leads to
    /// the menu.
    launched: bool,
    /// The number of players at which this host starts the match by itself.
    start_at: Option<u32>,
    /// Why no game could be opened or shown.
    problem: Option<String>,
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
    /// No game is on this machine yet; the player waits for the host or for more players.
    BeforeGame,
    /// The game goes on once the dropped players are back.
    Paused,
    /// The game is over on this machine, or never began.
    Over,
}

impl OnlineGame {
    /// The game over `session`, instead of one from the environment.
    #[cfg(test)]
    pub(super) fn over(session: OnlineSession) -> Self {
        Self {
            session: Some(session),
            launched: true,
            ..Self::default()
        }
    }

    /// Opens the environment's game on the first call, and returns what the match did
    /// since the last one. Call it once a frame, with the time since the last frame.
    pub(super) fn update(&mut self, network: &mut Network, elapsed: Duration) -> Vec<OnlineEvent> {
        if !std::mem::replace(&mut self.launched, true) {
            self.launch(network);
        }
        let Some(session) = &mut self.session else {
            return Vec::new();
        };
        let was_over = session.ending().is_some();
        let events = session.update(network, elapsed);
        if let (false, Some(ending)) = (was_over, session.ending()) {
            eprintln!("Catan online game over: {ending}");
        }
        self.start_when_full();
        events
    }

    fn launch(&mut self, network: &mut Network) {
        let launch = match Launch::from_environment() {
            Ok(Some(launch)) => launch,
            Ok(None) => return,
            Err(error) => return self.fail(error.to_string()),
        };
        match launch.open(network) {
            Ok(session) => {
                self.session = Some(session);
                self.start_at = launch.start_at;
            }
            Err(error) => self.fail(error.to_string()),
        }
    }

    /// Shows and logs `problem`, which keeps the online game from going on.
    pub(super) fn fail(&mut self, problem: String) {
        eprintln!("Catan online game failed: {problem}");
        self.problem = Some(problem);
    }

    fn start_when_full(&mut self) {
        let (Some(session), Some(count)) = (&mut self.session, self.start_at) else {
            return;
        };
        let players = session.lobby().map_or(0, |players| players.len());
        if !session.is_host() || players < count as usize {
            return;
        }
        self.start_at = None;
        if let Err(refusal) = session.start(randomness::game_seed()) {
            eprintln!("Catan could not start the online game: {refusal:?}");
        }
    }

    /// Asks the host for the local player's `next` move.
    pub(super) fn request(&mut self, next: Move) {
        if let Some(session) = &mut self.session {
            session.request(next.action, next.recording);
        }
    }

    /// Leaves the online game, and returns whether there was one.
    pub(super) fn leave(&mut self, network: &mut Network) -> bool {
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
                title: match ending {
                    Ending::Unreachable { .. } | Ending::Refused { .. } => "Could not join",
                    Ending::HostLeft | Ending::OutOfSync => "Online game over",
                },
                line: ending.to_string(),
                stop: Stop::Over,
            });
        }
        match game {
            Some(game) => paused_note(game, &session.dropped()),
            None => Some(lobby_note(session)),
        }
    }
}

/// Names the `dropped` players the game waits for, if any.
fn paused_note(game: &GameState, dropped: &[PlayerId]) -> Option<OnlineNote> {
    let names: Vec<&str> = dropped
        .iter()
        .map(|&player| game.player(player).name.as_str())
        .collect();
    (!names.is_empty()).then(|| OnlineNote {
        title: "Game paused",
        line: format!("Waiting for {} to rejoin", names.join(", ")),
        stop: Stop::Paused,
    })
}

fn lobby_note(session: &OnlineSession) -> OnlineNote {
    let Some(players) = session.lobby() else {
        return OnlineNote {
            title: "Joining",
            line: "Waiting for the host to answer.".to_owned(),
            stop: Stop::BeforeGame,
        };
    };
    let names: Vec<&str> = players.iter().map(|player| player.name.as_str()).collect();
    OnlineNote {
        title: "Waiting for players",
        line: format!("In the lobby: {}", names.join(", ")),
        stop: Stop::BeforeGame,
    }
}

#[cfg(test)]
mod tests;
