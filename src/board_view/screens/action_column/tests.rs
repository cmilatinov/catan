use super::*;
use crate::board_view::test_games::{after_setup, play_until};
use crate::rules::Phase;

/// A game in its main phase, with the active player's hand set to `hand`.
fn main_phase_with(hand: ResourceCounts) -> GameState {
    let mut state = play_until(after_setup(7), |state| state.phase() == Phase::Main)
        .expect("a main phase within 500 turns");
    let player = state.active_player();
    state.clear_hand(player);
    state.deal_resources(player, &hand);
    state
}

#[test]
fn only_what_the_hand_affords_is_available() {
    let state = main_phase_with(ROAD_COST);
    assert!(ColumnItem::Piece(Placement::Road).available(&state));
    assert!(!ColumnItem::Piece(Placement::City).available(&state));
    assert!(!ColumnItem::DevelopmentCard.available(&state));
    assert!(ColumnItem::Trade.available(&state));

    let state = main_phase_with(DEVELOPMENT_COST);
    assert!(ColumnItem::DevelopmentCard.available(&state));
    assert!(!ColumnItem::Piece(Placement::Road).available(&state));
}

#[test]
fn nothing_is_available_before_the_roll() {
    let mut state = after_setup(7);
    let player = state.active_player();
    state.clear_hand(player);
    state.deal_resources(player, &ResourceCounts::uniform(5));
    assert!(ColumnItem::ALL
        .into_iter()
        .all(|item| !item.available(&state)));
}

#[test]
fn used_up_pieces_are_not_available() {
    let mut state = main_phase_with(ResourceCounts::uniform(5));
    assert!(ColumnItem::Piece(Placement::Road).available(&state));
    let player = state.active_player();
    state.set_pieces(
        player,
        crate::rules::Pieces {
            roads: 0,
            ..state.player(player).pieces
        },
    );
    assert_eq!(
        ColumnItem::Piece(Placement::Road).left(&state, player),
        Some(0)
    );
    assert!(!ColumnItem::Piece(Placement::Road).available(&state));
}

#[test]
fn the_column_is_centred_on_the_right_edge() {
    let viewport = UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0));
    let first = item_rect(viewport, ColumnItem::Piece(Placement::Road));
    let last = item_rect(viewport, ColumnItem::Trade);
    assert_eq!(first.max.x, 1920.0 - MARGIN);
    assert_eq!(first.min.y + last.max.y, 1080.0);
    for item in ColumnItem::ALL {
        let rect = item_rect(viewport, item);
        let inside = UiPoint::new(rect.min.x + 1.0, rect.min.y + 1.0);
        assert_eq!(item_at(viewport, inside), Some(item));
    }
}
