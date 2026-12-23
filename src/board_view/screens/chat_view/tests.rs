use calyx_engine::ui::{Theme, UiInput, UiRuntime};

use super::*;
use crate::board_view::screens::{hand_area, scoreboard_rect};
use crate::board_view::test_games::after_setup;
use crate::rules::PlayerColor;

fn viewport(width: f32, height: f32) -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(width, height))
}

#[test]
fn the_chat_keeps_clear_of_the_scoreboard_the_chart_and_the_hand() {
    let state = after_setup(7);
    for viewport in [
        viewport(1920.0, 1080.0),
        viewport(1536.0, 864.0),
        viewport(1280.0, 720.0),
    ] {
        for (chart, open) in [(false, false), (false, true), (true, false), (true, true)] {
            let chat = chat_rect(viewport, &state, chart, open);
            assert!(chat.min.y > scoreboard_rect(viewport, &state).max.y);
            assert!(chat.min.y > roll_chart::bottom(viewport, &state, chart));
            assert!(chat.max.x < hand_area(viewport).min.x);
            assert!(chat.max.y < viewport.height());
        }
    }
}

#[test]
fn an_entry_wraps_inside_the_chat_and_keeps_every_word() {
    let mut ui = UiArena::default();
    let screen = Screen::new(&mut ui, viewport(1920.0, 1080.0), (0.0, 0.0), 1.0);
    let color = PlayerColor::Red;
    for name in ["Bartholomew of the Seven Sheep Meadows", &"W".repeat(50)] {
        let part = |text: &str, tone| Part {
            text: text.to_owned(),
            tone,
        };
        let said = ": who has wheat, I have so much sheep that it is not even funny anymore";
        let entry = Entry {
            parts: vec![part(name, Tone::Player { color }), part(said, Tone::Said)],
            ..Default::default()
        };
        let lines = wrapped(&screen, &entry);
        assert!(lines.len() > 1);
        let segments = lines.iter().flatten();
        assert!(segments
            .clone()
            .all(|segment| segment.right() <= INNER_WIDTH + 1.0));
        let shown: String = segments.map(|segment| segment.text.as_str()).collect();
        let letters = |text: &str| text.replace(' ', "");
        assert_eq!(letters(&shown), letters(&format!("{name}{said}")));
    }
}

#[test]
fn the_open_chat_scrolls_to_its_oldest_entry_with_its_bar_beside_the_text() {
    let state = after_setup(7);
    let mut chat = Chat::default();
    for number in 0..300 {
        chat.say(&state, state.active_player(), &format!("line {number}"));
    }
    let chat = chat.opened();
    let viewport = viewport(1280.0, 720.0);
    let rect = chat_rect(viewport, &state, false, true);
    let mut runtime = UiRuntime::default();
    let mut scroll = |scroll: f32| {
        let mut ui = UiArena::default();
        let root = view(&mut ui, viewport, rect, &chat);
        let input = UiInput {
            pointer_position: Some(UiPoint::new(rect.min.x + 40.0, rect.min.y + 40.0)),
            scroll,
            ..Default::default()
        };
        let frame = runtime.frame(&ui, root, viewport, input, &Theme::default());
        let area = frame.layout.find(&LOG.into()).expect("the log");
        area.scroll.clone().expect("what it shows")
    };
    let end = scroll(0.0);
    assert!(end.max_offset() > 0.0);
    assert_eq!(end.offset, end.max_offset());
    let bar = end.thumb().expect("a bar");
    let text_right = rect.min.x + (PADDING + INNER_WIDTH) * hud_scale(viewport);
    assert!(bar.min.x >= text_right && bar.max.x < rect.max.x);
    assert_eq!(scroll(1.0e6).offset, 0.0);
}

#[test]
fn an_entry_wraps_again_only_when_its_measure_changes() {
    let wrapping = Wrapping::default();
    let mut wrapped = 0;
    let mut wrap_at = |scale: f32| {
        let measure = Measure {
            scale,
            sample: 40.0,
        };
        wrapping.lines(measure, || {
            wrapped += 1;
            Vec::new()
        });
    };
    wrap_at(1.0);
    wrap_at(1.0);
    wrap_at(1.5);
    assert_eq!(wrapped, 2);
}
