//! A player's hand fanned across the bottom of the screen for a trade dialog: a click raises
//! a resource card as given and a second click drops it, with no limit on how many.
//! Development cards are not traded, so they stay dimmed.

use calyx_engine::input::Input;
use calyx_engine::ui::UiRect;

use crate::rules::{GameState, PlayerId, Resource, ResourceCounts};

use super::hand::{self, CardFace, CardId, HandLayout, Selection};
use super::hand_motion::ShownHand;
use super::pieces::PLACE_ACTION;
use super::screens::{hand_area, HudPointer};

/// The cards a player picked from their hand to trade away, and the card under the
/// pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct TradeHand {
    player: PlayerId,
    selection: Selection,
    hovered: Option<CardId>,
}

impl TradeHand {
    /// `player`'s hand with nothing picked.
    pub(super) fn new(player: PlayerId) -> Self {
        Self {
            player,
            selection: Selection::open(),
            hovered: None,
        }
    }

    fn cards(&self, state: &GameState) -> Vec<CardId> {
        hand::cards_of(state, self.player)
    }

    /// The hand fanned across the bottom of `viewport`, picked cards raised.
    pub(super) fn layout(&self, state: &GameState, viewport: UiRect) -> HandLayout {
        hand::layout(&self.cards(state), hand_area(viewport), self.hovered)
            .selecting(&self.selection)
            .dimming(CardId::is_resource)
    }

    /// Follows the pointer, so the card under it lifts and enlarges.
    pub(super) fn hover(&mut self, state: &GameState, input: &Input) {
        self.hovered = HudPointer::of(input)
            .and_then(|pointer| self.layout(state, pointer.viewport).card_at(pointer.at));
    }

    /// The resource card pressed this frame, if the press is on one.
    pub(super) fn pressed(&self, state: &GameState, input: &Input) -> Option<CardId> {
        if !input.action(PLACE_ACTION).just_pressed() {
            return None;
        }
        HudPointer::of(input).and_then(|pointer| self.card_at(state, &pointer))
    }

    /// The resource card under `pointer`, if any.
    pub(super) fn card_at(&self, state: &GameState, pointer: &HudPointer) -> Option<CardId> {
        self.layout(state, pointer.viewport)
            .card_at(pointer.at)
            .filter(|&card| card.is_resource())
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

    /// The hand with its picked cards raised, for the screen.
    pub(super) fn shown(&self, state: &GameState, viewport: UiRect) -> ShownHand {
        ShownHand {
            player: self.player,
            layout: self.layout(state, viewport),
        }
    }
}
