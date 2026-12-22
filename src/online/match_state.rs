//! A started match as every machine holds it: the seed, the seats, the game and its log.

use crate::rules::{self, Event, GameState, NewGameError, Rejection, Seed};

use super::message::{Seat, SequencedAction};

/// The match every machine replays the same way: a game from the seed and seats, and
/// every action applied to it in sequence order.
#[derive(Debug, Clone, PartialEq)]
pub struct MatchState {
    seed: Seed,
    seats: Vec<Seat>,
    game: GameState,
    log: Vec<SequencedAction>,
}

impl MatchState {
    pub fn start(seed: Seed, seats: Vec<Seat>) -> Result<Self, NewGameError> {
        let named: Vec<rules::Seat> = seats
            .iter()
            .map(|seat| rules::Seat {
                colour: seat.colour,
                name: seat.name.clone(),
            })
            .collect();
        let game = GameState::with_seats(&named, seed)?;
        Ok(Self {
            seed,
            seats,
            game,
            log: Vec::new(),
        })
    }

    /// The match after `log`, replayed without stopping on the way.
    pub fn replay(
        seed: Seed,
        seats: Vec<Seat>,
        log: Vec<SequencedAction>,
    ) -> Result<Self, ReplayError> {
        let mut state = Self::start(seed, seats).map_err(ReplayError::Start)?;
        for action in log {
            state.apply(action).map_err(ReplayError::Action)?;
        }
        Ok(state)
    }

    pub fn seed(&self) -> Seed {
        self.seed
    }

    pub fn seats(&self) -> &[Seat] {
        &self.seats
    }

    pub fn game(&self) -> &GameState {
        &self.game
    }

    pub fn log(&self) -> &[SequencedAction] {
        &self.log
    }

    /// The sequence number the next accepted action takes.
    pub fn next_sequence(&self) -> u32 {
        u32::try_from(self.log.len()).expect("a match's actions fit in u32")
    }

    /// Applies the next action in the log.
    ///
    /// # Panics
    /// If `action` is not the next in sequence: callers order actions first.
    pub fn apply(&mut self, action: SequencedAction) -> Result<Vec<Event>, Rejection> {
        assert_eq!(
            action.sequence,
            self.next_sequence(),
            "actions apply in order"
        );
        let events = self.game.apply(&action.action)?;
        self.log.push(action);
        Ok(events)
    }
}

/// Why a catch-up could not be replayed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReplayError {
    Start(NewGameError),
    Action(Rejection),
}
