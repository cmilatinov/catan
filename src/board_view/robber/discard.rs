//! The discard on a 7, made like a digital card game: the discarding player's resource
//! cards fan along the bottom of the screen, a click raises a card as selected and a
//! second click drops it, and the dialog above counts the cards left to pick and confirms
//! once the selection holds the number the rules ask for.

use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::{Action, GameState, PlayerId, Resource};

use super::super::hand::{self, CardFace, CardId, HandLayout, Selection};
use super::super::screens::{
    self, dialog_title, player_label, HudPointer, ResourceRow, RowCards, Screen,
};
use super::super::style::{NOTE, STATUS};
use super::RobberClick;

const WIDTH: f32 = 520.0;
const HEIGHT: f32 = 300.0;
const ROW_TOP: f32 = 112.0;
const ROW_CARD_WIDTH: f32 = 66.0;
/// The smallest scale the dialog takes in the band below the scoreboard, over the hand,
/// before it moves right of the scoreboard instead.
const BELOW_SCOREBOARD_MIN_SCALE: f32 = 0.9;
const COUNTER_TOP: f32 = 210.0;
const CONFIRM_TOP: f32 = 244.0;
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

    /// The player's resource cards in fan order. Development cards are not discarded.
    fn cards(&self, state: &GameState) -> Vec<CardId> {
        hand::hand_cards(&state.player(self.player).hand, &[])
    }

    /// The hand fanned across the bottom of `viewport`, picked cards raised.
    pub(super) fn layout(&self, state: &GameState, viewport: UiRect) -> HandLayout {
        hand::layout(&self.cards(state), viewport, self.hovered).selecting(&self.selection)
    }

    /// Follows the pointer, so the card under it lifts and enlarges.
    pub(super) fn hover(&mut self, state: &GameState, pointer: Option<&HudPointer>) {
        self.hovered =
            pointer.and_then(|pointer| self.layout(state, pointer.viewport).card_at(pointer.at));
    }

    /// The click on the card under `pointer`, if any.
    pub(super) fn card_click(
        &self,
        state: &GameState,
        pointer: &HudPointer,
    ) -> Option<RobberClick> {
        self.layout(state, pointer.viewport)
            .card_at(pointer.at)
            .map(RobberClick::Card)
    }

    pub(super) fn toggle(&mut self, card: CardId) {
        self.selection.toggle(card);
    }

    /// Picks one more card of `resource` from the hand.
    pub(super) fn pick(&mut self, state: &GameState, resource: Resource) {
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

    /// Applies the discard. On success the robber step moves on; otherwise nothing changes.
    pub(super) fn confirm(&self, state: &mut GameState) {
        let Some(action) = self.action() else {
            return;
        };
        if let Err(rejection) = state.apply(&action) {
            eprintln!("Discard refused: {rejection:?}");
        }
    }

    /// The counter under the picked row.
    fn counter(&self) -> String {
        match self.selection.left() {
            0 => "Ready to discard".to_owned(),
            1 => "Pick 1 more card".to_owned(),
            left => format!("Pick {left} more cards"),
        }
    }

    /// The dialog above the hand, and the hand with its picked cards raised.
    pub(super) fn view(
        &self,
        ui: &mut UiArena,
        viewport: UiRect,
        state: &GameState,
    ) -> UiNodeHandle {
        let area = dialog_area(viewport, state);
        let mut screen = Screen::centered_in(ui, viewport, area, WIDTH, HEIGHT);
        screen.frame(WIDTH, HEIGHT);
        self.dialog(&mut screen, state);
        let root = screen.root;
        let cards = screens::hand(ui, viewport, &self.layout(state, viewport));
        root.child(ui, cards)
    }

    fn dialog(&self, screen: &mut Screen<'_>, state: &GameState) {
        let owed = state.cards_to_discard(self.player);
        let title = format!("{} discards {owed} cards", player_label(self.player));
        dialog_title(screen, state, self.player, &title);
        let note = "Rolled 7 · click cards in your hand to pick them";
        screen.text([25.0, 72.0, 470.0, 26.0], note, NOTE);
        let row_left = (WIDTH - ResourceRow::width(ROW_CARD_WIDTH)) * 0.5;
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
            UiPoint::new(row_left, ROW_TOP),
            ROW_CARD_WIDTH,
            row,
        );
        let counter = format!(
            "{} of {owed} picked · {}",
            self.selection.count(),
            self.counter()
        );
        screen.text([25.0, COUNTER_TOP, 470.0, 24.0], counter, STATUS);
        let confirm = self.can_confirm(state);
        let id = confirm.then(|| RobberClick::Confirm.id());
        let rect = [25.0, CONFIRM_TOP, WIDTH - 50.0, 42.0];
        screen.button(rect, "Discard", id.as_deref(), confirm);
    }
}

/// Where the discard dialog is centred, clear of the scoreboard and of the highest a card
/// of the hand reaches. It is the band across the viewport below the scoreboard, which
/// keeps the dialog over the hand, while that band fits the dialog at nearly full size.
/// Otherwise
/// it is whichever of that band and the one right of the scoreboard fits it larger.
pub(super) fn dialog_area(viewport: UiRect, state: &GameState) -> UiRect {
    let scoreboard = screens::scoreboard_rect(viewport, state);
    let reach = hand::reach(viewport);
    let below = UiRect {
        min: UiPoint::new(0.0, scoreboard.max.y),
        max: UiPoint::new(viewport.width(), reach),
    };
    let beside = UiRect {
        min: UiPoint::new(scoreboard.max.x, 0.0),
        max: UiPoint::new(viewport.width(), reach),
    };
    let fit = |area| Screen::fit_scale(area, WIDTH, HEIGHT);
    if fit(below) >= BELOW_SCOREBOARD_MIN_SCALE || fit(below) >= fit(beside) {
        below
    } else {
        beside
    }
}
