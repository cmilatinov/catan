//! The discard on a 7, made like a digital card game: the discarding player's cards
//! fan along the bottom of the screen, a click raises a card as selected and a
//! second click drops it, and the dialog above counts the cards left to pick and confirms
//! once the selection holds the number the rules ask for.

use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::{Action, GameState, PlayerId, Resource};

use super::super::hand::{self, CardFace, CardId, HandLayout, Selection};
use super::super::hand_motion::ShownHand;
use super::super::screens::{
    self, dialog_title, hand_area, player_label, FooterAction, Hint, HudPointer, MouseButton,
    ResourceRow, RowCards, Screen, DIALOG_PADDING,
};
use super::super::style::NOTE;
use super::RobberClick;

const WIDTH: f32 = 312.0;
const HEIGHT: f32 = 206.0;
const ROW_TOP: f32 = 54.0;
const ROW_CARD_WIDTH: f32 = 48.0;
const COUNTER_TOP: f32 = 118.0;
const CONFIRM_TOP: f32 = 150.0;
/// The row that shows how many of each resource are picked. A click on one of its cards
/// picks one more card of that resource from the hand.
pub(super) const PICKED_ROW: ResourceRow = ResourceRow {
    name: "robber-picked",
};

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

    fn toggle(&mut self, card: CardId) {
        self.selection.toggle(card);
    }

    /// Picks one more card of `resource` from the hand.
    fn pick(&mut self, state: &GameState, resource: Resource) {
        let cards = self.cards(state);
        self.selection.pick(&cards, CardFace::Resource(resource));
    }

    /// The discard of the picked cards, once they are as many as the rules ask for.
    fn action(&self) -> Option<Action> {
        let action = Action::discard(self.player, self.selection.resources());
        self.selection.is_complete().then_some(action)
    }

    /// Whether the confirm button takes clicks: the pick is complete and the rules accept
    /// it.
    pub(super) fn can_confirm(&self, state: &GameState) -> bool {
        self.action()
            .is_some_and(|action| state.check(&action).is_ok())
    }

    /// Carries out `click`: a card picks or drops it, and a confirm returns the discard
    /// once the pick is complete.
    pub(super) fn clicked(&mut self, state: &GameState, click: RobberClick) -> Option<Action> {
        match click {
            RobberClick::Card(card) => self.toggle(card),
            RobberClick::Pick(resource) => self.pick(state, resource),
            RobberClick::Confirm => return self.action(),
            _ => {}
        }
        None
    }

    /// The counter under the picked row.
    fn counter(&self) -> String {
        match self.selection.left() {
            0 => "Ready to discard".to_owned(),
            1 => "Pick 1 more card from your hand".to_owned(),
            left => format!("Pick {left} more cards from your hand"),
        }
    }

    /// The dialog above the hand.
    pub(super) fn view(
        &self,
        ui: &mut UiArena,
        viewport: UiRect,
        state: &GameState,
    ) -> UiNodeHandle {
        let area = screens::above_hand(viewport, state);
        let mut screen = Screen::centered_in(ui, viewport, area, WIDTH, HEIGHT);
        screen.frame(WIDTH, HEIGHT);
        self.dialog(&mut screen, state);
        screen.root
    }

    fn dialog(&self, screen: &mut Screen<'_>, state: &GameState) {
        let owed = state.cards_to_discard(self.player);
        let title = format!("{} discards {owed} cards", player_label(state, self.player));
        dialog_title(screen, state, self.player, &title);
        let cards = self.cards(state);
        let takes = |resource| {
            self.selection
                .can_pick(&cards, CardFace::Resource(resource))
        };
        let row = RowCards {
            counts: Some(self.selection.resources()),
            takes: &takes,
        };
        screen.resource_row(
            PICKED_ROW,
            UiPoint::new(DIALOG_PADDING, ROW_TOP),
            ROW_CARD_WIDTH,
            row,
        );
        let width = WIDTH - 2.0 * DIALOG_PADDING;
        let counter = [DIALOG_PADDING, COUNTER_TOP, width, 24.0];
        screen.text(counter, self.counter(), NOTE);
        let confirm = self.can_confirm(state);
        let id = confirm.then(|| RobberClick::Confirm.id());
        let hint = Hint {
            button: MouseButton::Left,
            action: "Pick card",
        };
        let discard = FooterAction::primary("Discard", id);
        screen.footer(WIDTH, CONFIRM_TOP, &[hint], &[discard]);
    }
}
