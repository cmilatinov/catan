//! A player's resource cards fanned across the bottom of the screen for a trade dialog:
//! a click raises a card as given and a second click drops it, with no limit on how many.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiNodeHandle, UiRect};

use crate::rules::{GameState, PlayerId, Resource, ResourceCounts};

use super::hand::{self, CardFace, CardId, HandLayout, Selection};
use super::pieces::PLACE_ACTION;
use super::screens::{self, hand_area, HudPointer};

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

    /// The player's resource cards in fan order. Development cards are not traded.
    pub(super) fn cards(&self, state: &GameState) -> Vec<CardId> {
        hand::hand_cards(&state.player(self.player).hand, &[])
    }

    /// The hand fanned across the bottom of `viewport`, picked cards raised.
    pub(super) fn layout(&self, state: &GameState, viewport: UiRect) -> HandLayout {
        hand::layout(&self.cards(state), hand_area(viewport), self.hovered)
            .selecting(&self.selection)
    }

    /// Follows the pointer, so the card under it lifts and enlarges.
    pub(super) fn hover(&mut self, state: &GameState, input: &Input) {
        self.hovered = HudPointer::of(input)
            .and_then(|pointer| self.layout(state, pointer.viewport).card_at(pointer.at));
    }

    /// The card pressed this frame, if the press is on one.
    pub(super) fn pressed(&self, state: &GameState, input: &Input) -> Option<CardId> {
        if !input.action(PLACE_ACTION).just_pressed() {
            return None;
        }
        HudPointer::of(input).and_then(|pointer| self.card_at(state, &pointer))
    }

    /// The card under `pointer`, if any.
    pub(super) fn card_at(&self, state: &GameState, pointer: &HudPointer) -> Option<CardId> {
        self.layout(state, pointer.viewport).card_at(pointer.at)
    }

    pub(super) fn toggle(&mut self, card: CardId) {
        self.selection.toggle(card);
    }

    /// Picks one more card of `resource` from the hand, if one is left to pick.
    pub(super) fn pick(&mut self, state: &GameState, resource: Resource) {
        let cards = self.cards(state);
        self.selection.pick(&cards, CardFace::Resource(resource));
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

    /// The hand as a full-viewport layer.
    pub(super) fn view(
        &self,
        ui: &mut UiArena,
        viewport: UiRect,
        state: &GameState,
    ) -> UiNodeHandle {
        screens::hand(ui, viewport, &self.layout(state, viewport))
    }
}

/// `player`'s resource cards fanned across the bottom of `viewport` as a full-viewport
/// layer, with nothing picked, for a dialog that only shows the hand.
pub(super) fn shown(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    player: PlayerId,
) -> UiNodeHandle {
    let cards = hand::hand_cards(&state.player(player).hand, &[]);
    screens::hand(
        ui,
        viewport,
        &hand::layout(&cards, hand_area(viewport), None),
    )
}
