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
