//! The discard on a 7, made like a digital card game: the discarding player's cards fan
//! along the bottom of the screen, a click raises a card as picked and a second click puts
//! it back, and the action button in the bottom right discards them once they are as many
//! as the rules ask for.

use calyx_engine::ui::UiRect;

use crate::rules::{Action, GameState, PlayerId};

use super::super::hand::{self, CardId, HandLayout, Selection};
use super::super::hand_motion::ShownHand;
use super::super::screens::{hand_area, HudPointer, OwedDiscard};
use super::RobberClick;

/// One player's discard: the cards they picked and the card under the pointer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(in super::super) struct DiscardHand {
    pub(super) player: PlayerId,
    selection: Selection,
    hovered: Option<CardId>,
}

impl DiscardHand {
    /// A discard by `player` with nothing picked yet.
    pub(super) fn new(state: &GameState, player: PlayerId) -> Self {
        Self {
            player,
            selection: Selection::of(state.cards_to_discard(player)),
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

    /// The hand with its picked cards raised, for the screen.
    pub(super) fn shown(&self, state: &GameState, viewport: UiRect) -> ShownHand {
        ShownHand {
            player: self.player,
            layout: self.layout(state, viewport),
        }
    }

    /// Follows the pointer, so the card under it lifts and enlarges.
    pub(super) fn hover(&mut self, state: &GameState, pointer: Option<&HudPointer>) {
        self.hovered =
            pointer.and_then(|pointer| self.layout(state, pointer.viewport).card_at(pointer.at));
    }

    /// The click on the resource card under `pointer`, if any.
    pub(super) fn card_click(
        &self,
        state: &GameState,
        pointer: &HudPointer,
    ) -> Option<RobberClick> {
        self.layout(state, pointer.viewport)
            .card_at(pointer.at)
            .filter(|&card| card.is_resource())
            .map(RobberClick::Card)
    }

    /// The discard of the picked cards, once they are as many as the rules ask for.
    fn action(&self) -> Option<Action> {
        let action = Action::discard(self.player, self.selection.resources());
        self.selection.is_complete().then_some(action)
    }

    /// What the screen asks of the player: the cards they owe and picked, and the button
    /// that discards them once the pick is complete and the rules accept it.
    pub(super) fn owed(&self, state: &GameState) -> OwedDiscard {
        let legal = |action| state.check(&action).is_ok();
        let ready = self.action().is_some_and(legal);
        OwedDiscard {
            owed: state.cards_to_discard(self.player),
            picked: self.selection.count(),
            confirm: ready.then(|| RobberClick::Confirm.id()),
        }
    }

    /// Carries out `click`: a card picks it or puts it back, and a confirm returns the discard
    /// once the pick is complete.
    pub(super) fn clicked(&mut self, click: RobberClick) -> Option<Action> {
        match click {
            RobberClick::Card(card) => self.selection.toggle(card),
            RobberClick::Confirm => return self.action(),
            _ => {}
        }
        None
    }
}
