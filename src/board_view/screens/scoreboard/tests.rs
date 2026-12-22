use calyx_engine::ui::{PaintCommand, TextLabel, Theme, UiColor, UiInput, UiRuntime};

use super::*;
use crate::board_view::hand::HandLayout;
use crate::board_view::hand_motion::{HandMotion, ShownHand};
use crate::board_view::local_seat::LocalSeat;
use crate::board_view::test_games::after_setup;
use crate::rules::DevelopmentCard;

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

/// What one row of the drawn scoreboard says.
#[derive(Debug, PartialEq)]
struct RowText {
    name: String,
    name_color: UiColor,
    points: String,
}

/// The rows of the scoreboard as `seat` sees them with `hand` on the screen.
fn rows(state: &GameState, seat: LocalSeat, hand: &HandMotion) -> Vec<RowText> {
    let turn = TurnView {
        seat,
        build: None,
        tumbling: false,
        spot: None,
        hand,
    };
    let viewport = viewport(1920.0, 1080.0);
    let mut ui = UiArena::default();
    let root = scoreboard(&mut ui, viewport, state, turn, &Flights::default());
    let input = UiInput::default();
    let frame = UiRuntime::default().frame(&ui, root, viewport, input, &Theme::default());
    let label = |command| match command {
        PaintCommand::Label(label) => Some(label),
        _ => None,
    };
    let labels: Vec<TextLabel> = frame.paint_commands.into_iter().filter_map(label).collect();
    let row = |line: &[TextLabel]| match line {
        [name, _cards, points] => RowText {
            name: name.text.clone(),
            name_color: name.color,
            points: points.text.clone(),
        },
        _ => panic!("a row has a name, a card count and points"),
    };
    labels.chunks(3).map(row).collect()
}

fn points(rows: &[RowText]) -> Vec<&str> {
    rows.iter().map(|row| row.points.as_str()).collect()
}

/// The hand of `player` on a shared screen.
fn showing(player: PlayerId) -> HandMotion {
    let mut hand = HandMotion::default();
    let layout = HandLayout::default();
    let shown = ShownHand { player, layout };
    hand.show(shown, viewport(1920.0, 1080.0), Vec::new());
    hand
}

/// A game after setup, two points each, whose second player holds a victory point card.
fn game_with_a_victory_point_card() -> GameState {
    let mut state = after_setup(7);
    state.deal_development_card(PlayerId(1), DevelopmentCard::VictoryPoint, 0);
    state
}

#[test]
fn only_the_holder_of_a_victory_point_card_sees_it_counted_online() {
    let state = game_with_a_victory_point_card();
    let seen_by = |player| {
        let seat = LocalSeat::Fixed(player);
        rows(&state, seat, &showing(player))
    };
    assert_eq!(points(&seen_by(PlayerId(0))), ["2", "2", "2"]);
    assert_eq!(points(&seen_by(PlayerId(1))), ["2", "3", "2"]);
    assert_eq!(points(&seen_by(PlayerId(2))), ["2", "2", "2"]);
}

#[test]
fn a_shared_screen_counts_victory_point_cards_only_beside_their_holders_hand() {
    let state = game_with_a_victory_point_card();
    let beside = |hand| rows(&state, LocalSeat::HotSeat, &hand);
    assert_eq!(points(&beside(showing(PlayerId(0)))), ["2", "2", "2"]);
    assert_eq!(points(&beside(showing(PlayerId(1)))), ["2", "3", "2"]);
    let covered = HandMotion::default();
    assert_eq!(points(&beside(covered)), ["2", "2", "2"]);
}

#[test]
fn an_own_screen_accents_its_players_name_on_every_turn() {
    let state = after_setup(7);
    let accented = |seat, hand| {
        let rows = rows(&state, seat, &hand);
        let own = rows.into_iter().filter(|row| row.name_color == PRIMARY);
        own.map(|row| row.name).collect::<Vec<String>>()
    };
    for (index, player) in state.players().iter().enumerate() {
        let id = PlayerId::from_index(index);
        let own = accented(LocalSeat::Fixed(id), showing(id));
        assert_eq!(own, [player.name.clone()]);
        assert!(accented(LocalSeat::HotSeat, showing(id)).is_empty());
    }
}
