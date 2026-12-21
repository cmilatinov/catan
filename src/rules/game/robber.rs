//! Move the robber and steal one random card from an eligible player. A 7
//! starts with discards, while a knight goes straight to the move.

use super::super::board::Resource;
use super::super::hex::TileId;
use super::{
    Action, ActionKind, Event, GameState, Phase, PlayerId, Rejection, ResourceCounts, ResumePhase,
    RobberStep,
};

/// A player holding more than this many cards discards when a 7 is rolled.
const DISCARD_LIMIT: u32 = 7;

impl GameState {
    /// The cards `player` must discard now: half their hand, rounded down, while they are
    /// still to discard after a 7; none otherwise.
    pub fn cards_to_discard(&self, player: PlayerId) -> u32 {
        if self.discarding.contains(&player) {
            self.player(player).hand.total() / 2
        } else {
            0
        }
    }

    /// The players still to discard after a 7, in turn order from the active player.
    pub fn discarding_players(&self) -> Vec<PlayerId> {
        std::iter::once(self.active)
            .chain(self.seats_after(self.active))
            .filter(|player| self.discarding.contains(player))
            .collect()
    }

    /// The robber step a 7 starts with: one discard step for everyone holding more than
    /// 7 cards, or the move when nobody does.
    pub(super) fn start_robber(&mut self) {
        self.resume_phase = ResumePhase::Main;
        self.discarding = (0..self.players.len())
            .map(PlayerId::from_index)
            .filter(|&player| self.player(player).hand.total() > DISCARD_LIMIT)
            .collect();
        self.phase = self.robber_step_after_discards();
    }

    pub(super) fn start_knight_robber(&mut self) {
        self.interrupt(Phase::Robber(RobberStep::Move));
    }

    /// Every action during the discard step: only discards, from players still to make
    /// one, in any order.
    pub(super) fn check_discard_step(&self, action: &Action) -> Result<(), Rejection> {
        match action.kind {
            ActionKind::Discard { cards } => self.check_discard(action.player, &cards),
            _ => Err(Rejection::WrongPhase { phase: self.phase }),
        }
    }

    fn check_discard(&self, player: PlayerId, cards: &ResourceCounts) -> Result<(), Rejection> {
        if !self.discarding.contains(&player) {
            return Err(Rejection::NoDiscardOwed);
        }
        let required = self.cards_to_discard(player);
        if cards.total() != required {
            return Err(Rejection::WrongDiscardCount { required });
        }
        if !self.player(player).hand.covers(cards) {
            return Err(Rejection::DiscardNotInHand);
        }
        Ok(())
    }

    pub(super) fn check_move_robber(&self, tile: TileId) -> Result<(), Rejection> {
        self.check_phase(Phase::Robber(RobberStep::Move))?;
        if tile.index() >= self.grid.tile_count() {
            return Err(Rejection::UnknownTile);
        }
        if tile == self.board.robber {
            return Err(Rejection::RobberMustMove);
        }
        Ok(())
    }

    pub(super) fn check_steal(&self, player: PlayerId, victim: PlayerId) -> Result<(), Rejection> {
        let Phase::Robber(RobberStep::Steal { tile }) = self.phase else {
            return Err(Rejection::WrongPhase { phase: self.phase });
        };
        self.check_victim(player, victim, tile)
    }

    /// `victim` may be robbed by `thief` from `tile` when they are another player in the
    /// game with a building next to the tile and at least one card.
    fn check_victim(
        &self,
        thief: PlayerId,
        victim: PlayerId,
        tile: TileId,
    ) -> Result<(), Rejection> {
        if victim.index() >= self.players.len() {
            return Err(Rejection::UnknownPlayer);
        }
        if victim == thief {
            return Err(Rejection::CannotStealFromYourself);
        }
        let on_tile = self
            .grid
            .tile_corners(tile)
            .into_iter()
            .any(|corner| self.building(corner).is_some_and(|b| b.owner == victim));
        if !on_tile {
            return Err(Rejection::VictimNotOnRobberTile);
        }
        if self.player(victim).hand.total() == 0 {
            return Err(Rejection::VictimHasNoCards);
        }
        Ok(())
    }

    /// Moves checked cards from the player's hand to the bank. The robber moves once
    /// every player has discarded.
    pub(super) fn discard(&mut self, player: PlayerId, cards: &ResourceCounts) -> Vec<Event> {
        self.players[player.index()].hand.remove_counts(cards);
        self.bank.add_counts(cards);
        self.discarding.remove(&player);
        self.phase = self.robber_step_after_discards();
        vec![Event::CardsDiscarded {
            player,
            cards: *cards,
        }]
    }

    /// Moves the robber to a checked tile. The steal follows when someone can be robbed;
    /// otherwise the player resumes the phase interrupted by the robber.
    pub(super) fn move_robber(&mut self, player: PlayerId, tile: TileId) -> Vec<Event> {
        self.board.robber = tile;
        let mut events = vec![Event::RobberMoved { player, tile }];
        let anyone = (0..self.players.len())
            .map(PlayerId::from_index)
            .any(|victim| self.check_victim(player, victim, tile).is_ok());
        if anyone {
            self.phase = Phase::Robber(RobberStep::Steal { tile });
        } else {
            events.push(Event::NothingToSteal { tile });
            self.resume();
        }
        events
    }

    /// Takes one card from a checked victim, drawn by the state's generator, and hands it
    /// to the thief, then resumes the phase interrupted by the robber.
    pub(super) fn steal(&mut self, thief: PlayerId, victim: PlayerId) -> Vec<Event> {
        let hand = self.players[victim.index()].hand;
        let resource = nth_card(&hand, self.rng.below(hand.total()));
        self.players[victim.index()].hand.remove(resource, 1);
        self.players[thief.index()].hand.add(resource, 1);
        self.resume();
        vec![Event::CardStolen {
            thief,
            victim,
            resource,
        }]
    }

    /// The discard step while anyone is still to discard, the move after.
    fn robber_step_after_discards(&self) -> Phase {
        if self.discarding.is_empty() {
            Phase::Robber(RobberStep::Move)
        } else {
            Phase::Robber(RobberStep::Discard)
        }
    }
}

/// The resource of card `index` when the hand is laid out in [`Resource::ALL`] order.
///
/// # Panics
/// If the hand holds `index` or fewer cards.
fn nth_card(hand: &ResourceCounts, index: u32) -> Resource {
    let mut remaining = index;
    for resource in Resource::ALL {
        let held = hand.get(resource);
        if remaining < held {
            return resource;
        }
        remaining -= held;
    }
    panic!("the hand holds fewer than {} cards", index + 1)
}
