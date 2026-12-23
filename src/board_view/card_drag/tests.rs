use super::*;
use crate::board_view::hand::CardFace;
use crate::rules::DevelopmentCard;
use crate::rules::Knight;

const VIEWPORT_HEIGHT: f32 = 1080.0;

fn knight() -> CardId {
    CardId {
        face: CardFace::Development(DevelopmentCard::Knight(Knight::Officer)),
        copy: 0,
    }
}

/// A drag of the knight from (600, 900) to (`x`, `y`).
fn dragged_to(x: f32, y: f32) -> CardDrag {
    let mut drag = CardDrag::default();
    drag.grab(knight(), 600.0, UiPoint::new(600.0, 900.0));
    drag.follow(UiPoint::new(x, y), VIEWPORT_HEIGHT);
    drag
}

/// The lean after dragging right at `speed` for `seconds`, in frames of `rate` a second.
fn lean_after(speed: f32, seconds: f32, rate: u32) -> f32 {
    let mut drag = dragged_to(600.0, 600.0);
    for frame in 1..=(seconds * rate as f32).round() as u32 {
        let x = 600.0 + speed * frame as f32 / rate as f32;
        drag.follow(UiPoint::new(x, 600.0), VIEWPORT_HEIGHT);
        drag.sway(1.0 / rate as f32, VIEWPORT_HEIGHT);
    }
    drag.held().unwrap().lean
}

#[test]
fn a_held_card_follows_the_pointer() {
    let drag = dragged_to(640.0, 700.0);
    assert_eq!(drag.pressed(), Some(knight()));
    let held = drag.held().unwrap();
    assert_eq!(held.id, knight());
    assert_eq!(held.centre, UiPoint::new(640.0, 700.0));
}

#[test]
fn a_card_picked_up_by_its_side_moves_in_under_the_pointer() {
    let mut drag = CardDrag::default();
    drag.grab(knight(), 650.0, UiPoint::new(600.0, 900.0));
    drag.follow(UiPoint::new(600.0, 850.0), VIEWPORT_HEIGHT);
    assert_eq!(drag.held().unwrap().centre, UiPoint::new(620.0, 850.0));
}

#[test]
fn a_press_that_hardly_moves_is_a_click() {
    let distance = DRAG_DISTANCE * VIEWPORT_HEIGHT;
    let mut drag = dragged_to(600.0 + distance - 1.0, 900.0);
    assert_eq!(drag.pressed(), Some(knight()));
    assert_eq!(drag.held(), None, "the card stays in its place");
    assert_eq!(drag.release(), Some(Release::Clicked(knight())));
    assert_eq!(drag, CardDrag::default());
}

#[test]
fn a_card_dragged_off_and_back_is_dropped_and_not_clicked() {
    let mut drag = dragged_to(700.0, 900.0);
    drag.follow(UiPoint::new(600.0, 900.0), VIEWPORT_HEIGHT);
    assert!(matches!(drag.release(), Some(Release::Dropped(_))));
}

#[test]
fn a_held_card_that_left_the_hand_is_let_go() {
    let mut drag = dragged_to(700.0, 900.0);
    drag.keep(&KeptCards::default());
    assert_eq!(drag, CardDrag::default());
}

#[test]
fn a_card_let_go_past_the_threshold_is_offered_for_play() {
    let rise = PLAY_RISE * VIEWPORT_HEIGHT;
    let mut drag = dragged_to(640.0, 900.0 - rise - 1.0);
    assert!(drag.raised(VIEWPORT_HEIGHT));
    let Some(Release::Dropped(dropped)) = drag.release() else {
        panic!("a drag ends in a drop");
    };
    assert_eq!(dropped.id, knight());
    assert_eq!(dropped.centre.x, 640.0);
    assert_eq!(drag.pressed(), None);
}

#[test]
fn a_card_let_go_short_of_the_threshold_is_not_played() {
    let rise = PLAY_RISE * VIEWPORT_HEIGHT;
    assert!(!dragged_to(600.0, 900.0 - rise + 1.0).raised(VIEWPORT_HEIGHT));
}

#[test]
fn a_card_dragged_sideways_or_down_never_plays() {
    assert!(!dragged_to(1200.0, 900.0).raised(VIEWPORT_HEIGHT));
    assert!(!dragged_to(600.0, 1070.0).raised(VIEWPORT_HEIGHT));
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
