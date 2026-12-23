use super::*;
use crate::board_view::pieces::Placement;
use crate::board_view::test_games::{after_setup, after_setup_with_long_names};

fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0))
}

fn line(tooltip: &Tooltip, label: &str) -> String {
    let line = tooltip.lines.iter().find(|line| line.label == label);
    line.expect("the tooltip has the line").value.clone()
}

#[test]
fn a_build_button_shows_its_name_cost_and_pieces_left() {
    let state = after_setup(7);
    let city = ColumnItem::Piece(Placement::City);
    let tooltip = Tooltip::item(&state, state.active_player(), city);
    assert_eq!(tooltip.title, "City");
    assert_eq!(line(&tooltip, "Pieces left"), "4");
    let expected = [
        Resource::Wheat,
        Resource::Wheat,
        Resource::Stone,
        Resource::Stone,
        Resource::Stone,
    ];
    assert_eq!(tooltip.cost, expected);
}

#[test]
fn a_player_row_shows_the_counts_the_scoreboard_leaves_out() {
    let state = after_setup(7);
    let tooltip = Tooltip::player(&state, PlayerId::from_index(0));
    assert_eq!(line(&tooltip, "Development cards"), "0");
    assert_eq!(line(&tooltip, "Road length"), "1 (needs 5)");
    assert_eq!(line(&tooltip, "Knights played"), "0 (needs 3)");
}

#[test]
fn a_buttons_tooltip_opens_to_its_left_and_a_rows_to_its_right() {
    let road = ColumnItem::Piece(Placement::Road);
    let beside_button = beside_button(viewport(), road, 100.0);
    let button = action_column::item_rect(viewport(), road);
    assert!(beside_button.max.x < button.min.x);
    let player = PlayerId::from_index(0);
    let state = after_setup(7);
    let beside_row = super::beside_row(viewport(), &state, player, 100.0);
    assert!(beside_row.min.x > scoreboard::player_row(viewport(), &state, player).max.x);
}

#[test]
fn the_pointer_finds_the_row_icon_or_button_under_it() {
    let state = after_setup(7);
    let viewport = viewport();
    let at = |rect: UiRect| HudPointer {
        viewport,
        at: UiPoint::new(rect.min.x + 1.0, rect.min.y + 1.0),
    };
    let player = PlayerId::from_index(1);
    let row = at(scoreboard::player_row(viewport, &state, player));
    assert_eq!(HudSpot::at(&state, &row), Some(HudSpot::Player(player)));
    let icon = at(roll_chart::icon_rect(viewport, &state));
    assert_eq!(HudSpot::at(&state, &icon), Some(HudSpot::Rolls));
    let sort = at(turn::sort_button_rect(viewport));
    assert_eq!(HudSpot::at(&state, &sort), Some(HudSpot::SortHand));
    let button = at(action_column::item_rect(viewport, ColumnItem::Trade));
    let trade = HudSpot::Item(ColumnItem::Trade);
    assert_eq!(HudSpot::at(&state, &button), Some(trade));
}

#[test]
fn a_player_tooltip_has_the_whole_name() {
    let state = after_setup_with_long_names(7);
    let player = PlayerId::from_index(0);
    let name = &state.player(player).name;
    assert!(Tooltip::player(&state, player).title.starts_with(name));
}
