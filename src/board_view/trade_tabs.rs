//! What the two trade dialogs share: their place, width and columns, the right click that
//! lowers a count, and the Players and Bank tabs that switch between them.

use calyx_engine::input::Input;
use calyx_engine::ui::{UiArena, UiPoint, UiRect, UiSize};

use crate::rules::{GameState, Resource};

use super::bank_trade::BANK_OPEN;
use super::player_trade::TRADE_OPEN;
use super::screens::{
    above_hand, ButtonRole, DialogPlace, Hint, HudPointer, MouseButton, ResourceRow, Screen,
    DIALOG_PADDING,
};

/// The input action that lowers the count on the card under the pointer.
const LOWER_ACTION: &str = "lower_count";
/// How much bigger than other dialogs a trade dialog is drawn.
const ZOOM: f32 = 1.3;

/// The width of a trade dialog, in HUD units.
pub(super) const WIDTH: f32 = 620.0;
pub(super) const CARD_WIDTH: f32 = 48.0;
/// The left edge of the right-hand column: what the player asks for.
pub(super) const RIGHT_COLUMN: f32 = 328.0;

/// What the mouse does on a card that counts.
pub(super) const COUNT_HINTS: [Hint; 2] = [
    Hint {
        button: MouseButton::Left,
        action: "Raise count",
    },
    Hint {
        button: MouseButton::Right,
        action: "Lower count",
    },
];

const TAB_WIDTH: f32 = 84.0;
const TAB_HEIGHT: f32 = 28.0;
const TAB_TOP: f32 = 14.0;
/// Where the title of a dialog with the tabs ends.
pub(super) const TITLE_RIGHT: f32 = WIDTH - DIALOG_PADDING - 2.0 * TAB_WIDTH - 20.0;

/// Where a trade dialog `height` high is drawn: centred above the hand.
pub(super) fn dialog_place(viewport: UiRect, state: &GameState, height: f32) -> DialogPlace {
    let area = above_hand(viewport, state);
    DialogPlace::centred(viewport, area, UiSize::new(WIDTH, height), ZOOM)
}

/// The furthest left a trade dialog of any height reaches. No other dialog is wider.
pub(super) fn leftmost_edge(viewport: UiRect, state: &GameState) -> f32 {
    dialog_place(viewport, state, 0.0).origin().x
}

/// The framed screen of a trade dialog `height` high.
pub(super) fn trade_screen<'a>(
    ui: &'a mut UiArena,
    viewport: UiRect,
    state: &GameState,
    height: f32,
) -> Screen<'a> {
    let mut screen = Screen::at(ui, viewport, dialog_place(viewport, state, height));
    screen.frame(WIDTH, height);
    screen
}

/// Where the pointer is in the units of a trade dialog `height` high, on the frame the
/// player presses to lower a count.
pub(super) fn lowering_at(state: &GameState, input: &Input, height: f32) -> Option<UiPoint> {
    if !input.action(LOWER_ACTION).just_pressed() {
        return None;
    }
    let pointer = HudPointer::of(input)?;
    Some(dialog_place(pointer.viewport, state, height).units(pointer.at))
}

/// The resource whose card of the row at `at` is under `point`, both in dialog units.
pub(super) fn row_card_at(at: UiPoint, point: UiPoint) -> Option<Resource> {
    ResourceRow::card_at(at, CARD_WIDTH, point)
}

/// Whom the active player trades with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TradeTab {
    Players,
    Bank,
}

impl TradeTab {
    fn other(self) -> Self {
        match self {
            Self::Players => Self::Bank,
            Self::Bank => Self::Players,
        }
    }
}

/// Draws both tabs at the top right of a trade dialog. The tab that is not `open` takes
/// clicks as the id that opens its dialog, and is drawn first: the tabs share an edge, which
/// belongs to the open tab's outline.
pub(super) fn trade_tabs(screen: &mut Screen<'_>, open: TradeTab) {
    let bank = WIDTH - DIALOG_PADDING - TAB_WIDTH;
    let mut draw = |tab: TradeTab| {
        let (left, label, id) = match tab {
            TradeTab::Players => (bank - TAB_WIDTH, "Players", TRADE_OPEN),
            TradeTab::Bank => (bank, "Bank", BANK_OPEN),
        };
        let selected = tab == open;
        let id = (!selected).then_some(id);
        let rect = [left, TAB_TOP, TAB_WIDTH, TAB_HEIGHT];
        screen.button(rect, label, id, ButtonRole::Choice { chosen: selected });
    };
    draw(open.other());
    draw(open);
}

#[cfg(test)]
mod tests;
