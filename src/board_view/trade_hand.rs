//! The cards a player picks from their hand for a trade dialog: a click raises a resource
//! card as given and a second click drops it, with no limit on how many. Development cards
//! are not traded.

use crate::rules::{GameState, PlayerId, Resource, ResourceCounts};

use super::hand::{self, CardFace, CardId, Selection};
use super::hand_motion::PickedHand;

/// The cards a player picked from their hand to trade away.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TradeHand {
    player: PlayerId,
    selection: Selection,
}

impl TradeHand {
    /// `player`'s hand with nothing picked.
    pub(super) fn new(player: PlayerId) -> Self {
        Self {
            player,
            selection: Selection::open(),
        }
    }

    fn cards(&self, state: &GameState) -> Vec<CardId> {
        hand::cards_of(state, self.player)
    }

    pub(super) fn toggle(&mut self, card: CardId) {
        self.selection.toggle(card);
    }

    /// Picks one more card of `resource` from the hand, if one is left to pick.
    pub(super) fn pick(&mut self, state: &GameState, resource: Resource) {
        let cards = self.cards(state);
        self.selection.pick(&cards, CardFace::Resource(resource));
    }

    /// Takes back one picked card of `resource`, if one is picked.
    pub(super) fn unpick(&mut self, resource: Resource) {
        self.selection.unpick(CardFace::Resource(resource));
    }

    /// Whether the hand holds a card of `resource` that is not picked yet.
    pub(super) fn can_pick(&self, state: &GameState, resource: Resource) -> bool {
        let cards = self.cards(state);
        self.selection
            .can_pick(&cards, CardFace::Resource(resource))
    }

    /// Picks exactly `count` cards of `resource`, dropping every other pick.
    pub(super) fn pick_only(&mut self, state: &GameState, resource: Resource, count: u32) {
        self.clear();
        for _ in 0..count {
            self.pick(state, resource);
        }
    }

    /// Drops every pick, as after the hand changed.
    pub(super) fn clear(&mut self) {
        self.selection = Selection::open();
    }

    /// The picked cards, counted by resource.
    pub(super) fn resources(&self) -> ResourceCounts {
        self.selection.resources()
    }

    /// The hand with its picked cards, for the screen.
    pub(super) fn shown(&self) -> PickedHand {
        PickedHand {
            player: self.player,
            selection: self.selection.clone(),
        }
    }
}
