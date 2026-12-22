use std::time::{Duration, Instant};

use calyx_engine::ui::{PaintCommand, Theme, UiInput, UiRuntime};
use egui::Pos2;

use super::super::hand_area;
use super::*;
use crate::board_view::test_games::{after_setup, play_out_robber};
use crate::board_view::test_table::Table;
use crate::board_view::trade_tabs::dialog_place;
use crate::rules::{Action, PlayerColor, Seed};

fn viewport(width: f32, height: f32) -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(width, height))
}

/// A game whose players rolled each of `rolls` in turn.
fn game_after(rolls: &[Dice]) -> GameState {
    let mut state = after_setup(7);
    for &dice in rolls {
        let player = state.active_player();
        state.apply(&Action::roll(player, dice)).expect("a roll");
        play_out_robber(&mut state);
        state.apply(&Action::end_turn(player)).expect("a turn over");
    }
    state
}

fn dice(first: u32, second: u32) -> Dice {
    Dice { first, second }
}

/// Every line of text on the chart of `state`.
fn texts(state: &GameState) -> Vec<String> {
    let viewport = viewport(1920.0, 1080.0);
    let mut ui = UiArena::default();
    let root = chart(&mut ui, viewport, state, false);
    let input = UiInput::default();
    let frame = UiRuntime::default().frame(&ui, root, viewport, input, &Theme::default());
    let text = |command| match command {
        PaintCommand::Label(label) => Some(label.text),
        _ => None,
    };
    frame.paint_commands.into_iter().filter_map(text).collect()
}

#[test]
fn a_bar_counts_its_total_and_only_the_last_roll_stands_out() {
    let state = game_after(&[dice(2, 6), dice(3, 4), dice(4, 4)]);
    let bars = bars(&state);
    let bar = |total| *bars.iter().find(|bar| bar.total == total).unwrap();
    assert_eq!(bar(8).count, 2);
    assert_eq!(bar(7).count, 1);
    assert_eq!(bar(2).count, 0);
    let last: Vec<u32> = bars
        .iter()
        .filter(|bar| bar.last)
        .map(|b| b.total)
        .collect();
    assert_eq!(last, [8]);
}

#[test]
fn the_chart_names_its_totals_the_rolls_and_the_last_roll() {
    let texts = texts(&game_after(&[dice(2, 6), dice(3, 4), dice(4, 4)]));
    assert_eq!(texts[..2], ["Dice rolls", "2"]);
    assert!(texts.contains(&"3 rolls".to_owned()));
    assert!(texts.contains(&"Last: 8".to_owned()));
    assert!(!texts.contains(&"No rolls yet".to_owned()));
}

#[test]
fn before_the_first_roll_the_chart_says_so_over_its_empty_axis() {
    let texts = texts(&after_setup(7));
    let totals: Vec<String> = (2..=12).map(|total| total.to_string()).collect();
    assert_eq!(texts[0], "Dice rolls");
    assert_eq!(texts[1..12], totals);
    assert_eq!(texts[12..], ["No rolls yet"]);
}

#[test]
fn the_icon_and_the_chart_cover_no_other_part_of_the_hud() {
    let colors = &PlayerColor::ALL[..4];
    let state = GameState::new(colors, Seed(7)).expect("four distinct colors");
    // The first is a window of 1280x720 on a screen scaled to 125%.
    for viewport in [
        viewport(1024.0, 576.0),
        viewport(1280.0, 720.0),
        viewport(1920.0, 1080.0),
        viewport(2560.0, 1440.0),
    ] {
        let icon = icon_rect(viewport, &state);
        let chart = chart_rect(viewport, &state, false);
        assert!(icon.min.y > scoreboard_rect(viewport, &state).max.y);
        assert!(chart.min.y > icon.max.y);
        // The control hints of the discard are at the bottom of this column.
        assert!(chart.max.x <= hand_area(viewport).min.x);
        assert!(chart.max.y < viewport.height() * 0.75);
        let beside_dialog = chart_rect(viewport, &state, true);
        for height in [200.0, 420.0, 560.0] {
            let dialog = dialog_place(viewport, &state, height).origin();
            assert!(beside_dialog.max.x <= dialog.x, "{viewport:?}");
        }
    }
}

#[test]
fn the_chart_shrinks_only_beside_a_dialog_in_a_small_window() {
    let state = after_setup(7);
    let width = |viewport, dialog_open| chart_rect(viewport, &state, dialog_open).width();
    let small = viewport(1024.0, 576.0);
    assert!(width(small, true) < width(small, false));
    assert!(width(small, true) >= scoreboard_rect(small, &state).width());
    let large = viewport(1920.0, 1080.0);
    assert_eq!(width(large, true), width(large, false));
}

#[test]
fn two_digits_fit_a_column() {
    let ui = UiArena::default();
    let column = INNER_WIDTH / 11.0;
    for text in ["10", "12", "20", "88"] {
        let width = ui.measure_text(CAPTION.font, CAPTION.size, text).width;
        assert!(width < column, "{text} is {width} wide");
    }
}

/// Whether the screen of `table` says `text`.
fn says(table: &Table, text: &str) -> bool {
    table.texts().iter().any(|line| line == text)
}

/// Rests the pointer of `table` on the icon.
fn point_at_icon(table: &mut Table) {
    let state = table.game().expect("a game on the table");
    let icon = icon_rect(viewport(1280.0, 720.0), &state);
    table.point_at(Pos2::new(icon.min.x + 4.0, icon.min.y + 4.0));
}

#[test]
fn the_chart_shows_under_the_pointer_and_counts_a_roll_once_its_dice_rest() {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.step_until_the_game();
    table.write(|board| {
        let session = board.session.as_mut().expect("a game on the table");
        session.state = after_setup(7);
    });
    table.step();
    assert!(!says(&table, "Dice rolls"));
    point_at_icon(&mut table);
    assert!(says(&table, "No rolls yet"));

    table.click("catan-roll");
    point_at_icon(&mut table);
    assert!(says(&table, "Rolling…") && says(&table, "No rolls yet"));
    let start = Instant::now();
    while says(&table, "Rolling…") {
        assert!(start.elapsed() < Duration::from_secs(20), "no roll");
        table.step();
    }
    assert!(says(&table, "1 roll"));
    table.point_at(Pos2::new(640.0, 20.0));
    assert!(!says(&table, "Dice rolls"));
}
