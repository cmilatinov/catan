//! Move the robber and steal one random card from an eligible player. A 7
//! starts with discards, while a knight goes straight to the move.

use serde::{Deserialize, Serialize};

use super::super::board::Resource;
use super::super::hex::TileId;
use super::{Event, GameState, Phase, PlayerId, Rejection, ResourceCounts, RobberStep};

/// A player holding more than this many cards discards when a 7 is rolled.
const DISCARD_LIMIT: u32 = 7;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub(super) enum RobberResume {
    Roll,
    #[default]
    Main,
}

impl GameState {
    /// The cards `player` must discard now: half their hand, rounded down, while it is
    /// their discard step; none otherwise.
    pub fn cards_to_discard(&self, player: PlayerId) -> u32 {
        match self.phase {
            Phase::Robber(RobberStep::Discard { player: discarding }) if discarding == player => {
                self.player(player).hand.total() / 2
            }
            _ => 0,
        }
    }

    /// The player who acts next: the discarding player during discards, otherwise the
    /// active player.
    pub(super) fn acting_player(&self) -> PlayerId {
        match self.phase {
            Phase::Robber(RobberStep::Discard { player }) => player,
            _ => self.active,
        }
    }

    /// The robber step a 7 starts with: the first discard, or the move when nobody holds
    /// more than 7 cards.
    pub(super) fn start_robber(&mut self) {
        self.robber_resume = RobberResume::Main;
        self.phase = self.robber_step_after(None);
    }

    pub(super) fn start_knight_robber(&mut self) {
        self.robber_resume = match self.phase {
            Phase::Roll => RobberResume::Roll,
            _ => RobberResume::Main,
        };
        self.phase = Phase::Robber(RobberStep::Move);
    }

    fn finish_robber(&mut self) {
        self.phase = match std::mem::take(&mut self.robber_resume) {
            RobberResume::Roll => Phase::Roll,
            RobberResume::Main => Phase::Main,
        };
    }

    pub(super) fn check_discard(
        &self,
        player: PlayerId,
        cards: &ResourceCounts,
    ) -> Result<(), Rejection> {
        let Phase::Robber(RobberStep::Discard { .. }) = self.phase else {
            return Err(Rejection::WrongPhase { phase: self.phase });
        };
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

    /// Moves checked cards from the player's hand to the bank, then hands over to the
    /// next discarding player or to the robber move.
    pub(super) fn discard(&mut self, player: PlayerId, cards: &ResourceCounts) -> Vec<Event> {
        self.players[player.index()].hand.remove_counts(cards);
        self.bank.add_counts(cards);
        self.phase = self.robber_step_after(Some(player));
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
            self.finish_robber();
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
        self.finish_robber();
        vec![Event::CardStolen {
            thief,
            victim,
            resource,
        }]
    }

    /// The robber step after `discarded` has discarded, or at the start with `None`: the
    /// next player in turn order from the active player who holds more than 7 cards, or
    /// the move once every such player has discarded.
    fn robber_step_after(&self, discarded: Option<PlayerId>) -> Phase {
        let count = self.players.len();
        let active = self.active.index();
        // Seats in turn order from the active player, as offsets from them.
        let first = match discarded {
            Some(player) => (player.index() + count - active) % count + 1,
            None => 0,
        };
        (first..count)
            .map(|offset| PlayerId::from_index((active + offset) % count))
            .find(|&player| self.player(player).hand.total() > DISCARD_LIMIT)
            .map_or(Phase::Robber(RobberStep::Move), |player| {
                Phase::Robber(RobberStep::Discard { player })
            })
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
