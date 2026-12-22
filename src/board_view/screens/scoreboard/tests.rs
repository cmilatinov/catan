use super::*;
use crate::board_view::test_games::after_setup;

fn viewport(width: f32, height: f32) -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(width, height))
}

#[test]
fn the_scoreboard_is_a_small_panel_in_the_top_left() {
    let state = after_setup(7);
    let board = scoreboard_rect(viewport(1920.0, 1080.0), &state);
    assert_eq!(board.min, UiPoint::new(MARGIN, MARGIN));
    assert_eq!(board.size(), UiSize::new(WIDTH, 3.0 * ROW_HEIGHT));
}

#[test]
fn each_point_of_the_scoreboard_belongs_to_one_players_row() {
    let state = after_setup(7);
    for viewport in [viewport(1920.0, 1080.0), viewport(1280.0, 720.0)] {
        for seat in 0..state.players().len() {
            let player = PlayerId::from_index(seat);
            let row = player_row(viewport, player);
            let middle = UiPoint::new((row.min.x + row.max.x) * 0.5, (row.min.y + row.max.y) * 0.5);
            assert_eq!(row_at(viewport, &state, middle), Some(player));
        }
        let below = UiPoint::new(40.0, viewport.height() * 0.5);
        assert_eq!(row_at(viewport, &state, below), None);
    }
}

#[test]
fn a_card_lands_inside_its_players_row() {
    let viewport = viewport(1920.0, 1080.0);
    let player = PlayerId::from_index(2);
    let row = player_row(viewport, player);
    let card = landing_card(viewport, player);
    assert!(row.contains(card.min));
    assert!(card.max.x <= row.max.x && card.max.y <= row.max.y);
}
