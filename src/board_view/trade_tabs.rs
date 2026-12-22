//! What the two trade dialogs share: their width and columns, and the Players and Bank tabs
//! that switch between them.

use super::bank_trade::BANK_OPEN;
use super::player_trade::TRADE_OPEN;
use super::screens::{Screen, DIALOG_PADDING};

/// The width of a trade dialog, in HUD units.
pub(super) const WIDTH: f32 = 620.0;
pub(super) const CARD_WIDTH: f32 = 48.0;
/// The left edge of the right-hand column: what the player asks for.
pub(super) const RIGHT_COLUMN: f32 = 328.0;
pub(super) const BUTTON_WIDTH: f32 = 110.0;

const TAB_WIDTH: f32 = 84.0;
const TAB_HEIGHT: f32 = 28.0;
const TAB_TOP: f32 = 14.0;

/// Whom the active player trades with.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum TradeTab {
    Players,
    Bank,
}

/// Draws both tabs at the top right of a trade dialog. The tab that is not `open` takes
/// clicks as the id that opens its dialog.
pub(super) fn trade_tabs(screen: &mut Screen<'_>, open: TradeTab) {
    let bank = WIDTH - DIALOG_PADDING - TAB_WIDTH;
    let mut tab = |tab: TradeTab, left: f32, label: &str, id: &str| {
        let selected = tab == open;
        let id = (!selected).then_some(id);
        let rect = [left, TAB_TOP, TAB_WIDTH, TAB_HEIGHT];
        screen.button(rect, label, id, selected);
    };
    tab(TradeTab::Players, bank - TAB_WIDTH, "Players", TRADE_OPEN);
    tab(TradeTab::Bank, bank, "Bank", BANK_OPEN);
}
