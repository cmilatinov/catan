use super::*;
use crate::board_view::hand;
use crate::board_view::screens::scoreboard_rect;
use crate::board_view::screens::turn::{hand_area, on_hud};
use crate::board_view::test_games::after_setup;

fn viewports() -> [UiRect; 3] {
    [(1280.0, 720.0), (1920.0, 1080.0), (2560.0, 1440.0)]
        .map(|(width, height)| UiRect::from_min_size(UiPoint::ZERO, UiSize::new(width, height)))
}

#[test]
fn a_resting_card_and_its_caption_are_clear_of_the_hud_and_the_hand() {
    let state = after_setup(7);
    for viewport in viewports() {
        let scale = hud_scale(viewport);
        let widest = "WWWWWWWWWWWW played Year of plenty";
        let mut ui = UiArena::default();
        let text = Screen::new(&mut ui, viewport, (0.0, 0.0), scale).text_width(widest, TITLE);
        let caption = scaled(caption_rect(viewport, text), scale);
        let card = rest_rect(viewport);
        assert!(caption.min.y >= 0.0, "{viewport:?}");
        assert!(caption.max.y < card.min.y, "{viewport:?}");
        assert!(caption.min.x > scoreboard_rect(viewport, &state).max.x);
        assert!(card.max.y < hand::reach(viewport), "{viewport:?}");
        assert!(card.min.x > hand_area(viewport).min.x);
        for rect in [caption, card] {
            for corner in [rect.min, rect.max] {
                assert!(!on_hud(viewport, &state, LocalSeat::HotSeat, corner));
            }
        }
    }
}
