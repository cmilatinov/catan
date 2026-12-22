use super::*;
use crate::board_view::hand::CardFace;
use crate::rules::DevelopmentCard;

const VIEWPORT_HEIGHT: f32 = 1080.0;

fn knight() -> CardId {
    CardId {
        face: CardFace::Development(DevelopmentCard::Knight),
        copy: 0,
    }
}

/// A drag of the knight from (600, 900) to (`x`, `y`).
fn dragged_to(x: f32, y: f32) -> CardDrag {
    let mut drag = CardDrag::default();
    drag.grab(knight(), 600.0, UiPoint::new(600.0, 900.0));
    drag.follow(UiPoint::new(x, y));
    drag
}

/// The lean after dragging right at `speed` for `seconds`, in frames of `rate` a second.
fn lean_after(speed: f32, seconds: f32, rate: u32) -> f32 {
    let mut drag = dragged_to(600.0, 600.0);
    for frame in 1..=(seconds * rate as f32).round() as u32 {
        let x = 600.0 + speed * frame as f32 / rate as f32;
        drag.follow(UiPoint::new(x, 600.0));
        drag.sway(1.0 / rate as f32, VIEWPORT_HEIGHT);
    }
    drag.held().unwrap().lean
}

#[test]
fn a_held_card_follows_the_pointer() {
    let drag = dragged_to(640.0, 700.0);
    assert!(drag.holding());
    let held = drag.held().unwrap();
    assert_eq!(held.id, knight());
    assert_eq!(held.centre, UiPoint::new(640.0, 700.0));
}

#[test]
fn a_card_picked_up_by_its_side_moves_in_under_the_pointer() {
    let mut drag = CardDrag::default();
    drag.grab(knight(), 650.0, UiPoint::new(600.0, 900.0));
    assert_eq!(drag.held().unwrap().centre, UiPoint::new(620.0, 900.0));
}

#[test]
fn a_card_let_go_past_the_threshold_is_offered_for_play() {
    let rise = PLAY_RISE * VIEWPORT_HEIGHT;
    let mut drag = dragged_to(600.0, 900.0 - rise - 1.0);
    assert_eq!(drag.release(VIEWPORT_HEIGHT), Some(knight()));
    assert!(!drag.holding());
}

#[test]
fn a_card_let_go_short_of_the_threshold_is_not_played() {
    let rise = PLAY_RISE * VIEWPORT_HEIGHT;
    let mut drag = dragged_to(600.0, 900.0 - rise + 1.0);
    assert_eq!(drag.release(VIEWPORT_HEIGHT), None);
    assert!(!drag.holding());
}

#[test]
fn a_card_dragged_sideways_or_down_never_plays() {
    let mut sideways = dragged_to(1200.0, 900.0);
    assert_eq!(sideways.release(VIEWPORT_HEIGHT), None);
    let mut down = dragged_to(600.0, 1070.0);
    assert_eq!(down.release(VIEWPORT_HEIGHT), None);
}

#[test]
fn a_held_card_leans_with_sideways_speed_up_to_the_limit() {
    let slow = lean_after(200.0, 0.5, 60);
    let fast = lean_after(500.0, 0.5, 60);
    assert!(slow > 0.0 && fast > slow);
    assert!((lean_after(-200.0, 0.5, 60) + slow).abs() < 1e-4);
    assert_eq!(lean_after(5000.0, 0.5, 60), MAX_LEAN);
}

#[test]
fn a_held_card_straightens_when_the_pointer_stops() {
    let mut drag = dragged_to(700.0, 600.0);
    drag.sway(0.1, VIEWPORT_HEIGHT);
    assert!(drag.held().unwrap().lean > 0.1);
    for _ in 0..60 {
        drag.sway(1.0 / 60.0, VIEWPORT_HEIGHT);
    }
    assert!(drag.held().unwrap().lean.abs() < 1e-3);
}

#[test]
fn the_lean_is_the_same_at_any_frame_rate() {
    let difference = lean_after(400.0, 0.1, 30) - lean_after(400.0, 0.1, 720);
    assert!(difference.abs() < 1e-3);
}
