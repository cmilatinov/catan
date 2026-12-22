use calyx_engine::ui::{Border, PaintCommand, Theme, UiInput, UiRuntime};

use super::super::style::{BORDER_WIDTH, RING};
use super::*;

/// The borders painted for the tabs while `open` is open, back to front.
fn borders(open: TradeTab) -> Vec<(UiRect, Border)> {
    let viewport = UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0));
    let mut ui = UiArena::default();
    let mut screen = Screen::new(&mut ui, viewport, (0.0, 0.0), 1.0);
    trade_tabs(&mut screen, open);
    let root = screen.root;
    let input = UiInput::default();
    let frame = UiRuntime::default().frame(&ui, root, viewport, input, &Theme::default());
    let border = |command: PaintCommand| match command {
        PaintCommand::StrokeRect { rect, border, .. } => Some((rect, border)),
        _ => None,
    };
    frame
        .paint_commands
        .into_iter()
        .filter_map(border)
        .collect()
}

#[test]
fn the_open_tabs_outline_covers_the_edge_it_shares() {
    let bank = WIDTH - DIALOG_PADDING - TAB_WIDTH;
    for (open, left) in [
        (TradeTab::Players, bank - TAB_WIDTH),
        (TradeTab::Bank, bank),
    ] {
        let borders = borders(open);
        assert_eq!(borders.len(), 2);
        let (rect, border) = borders[1];
        assert_eq!(rect.min.x, left, "{open:?} is drawn last");
        assert_eq!(border, Border::solid(RING, BORDER_WIDTH));
    }
}
