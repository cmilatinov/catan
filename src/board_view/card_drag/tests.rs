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
    drag.grab(knight(), UiPoint::new(600.0, 900.0));
    drag.follow(UiPoint::new(x, y));
    drag
}

#[test]
fn a_held_card_follows_the_pointer() {
    let drag = dragged_to(640.0, 700.0);
    assert!(drag.holding());
    assert_eq!(drag.card(), Some(knight()));
    assert_eq!(
        drag.offset(knight()),
        Some(DragOffset { x: 40.0, y: -200.0 })
    );
}

#[test]
fn a_card_let_go_past_the_threshold_is_offered_for_play() {
    let rise = PLAY_RISE * VIEWPORT_HEIGHT;
    let mut drag = dragged_to(600.0, 900.0 - rise - 1.0);
    assert_eq!(drag.release(VIEWPORT_HEIGHT), Some(knight()));
    drag.played();
    assert_eq!(drag.card(), None);
}

#[test]
fn a_card_let_go_short_of_the_threshold_falls_back() {
    let rise = PLAY_RISE * VIEWPORT_HEIGHT;
    let mut drag = dragged_to(600.0, 900.0 - rise + 1.0);
    assert_eq!(drag.release(VIEWPORT_HEIGHT), None);
    assert!(!drag.holding());
    assert_eq!(drag.card(), Some(knight()));
}

#[test]
fn a_card_dragged_sideways_or_down_never_plays() {
    let mut sideways = dragged_to(1200.0, 900.0);
    assert_eq!(sideways.release(VIEWPORT_HEIGHT), None);
    let mut down = dragged_to(600.0, 1070.0);
    assert_eq!(down.release(VIEWPORT_HEIGHT), None);
}

#[test]
fn a_refused_card_eases_back_into_its_slot() {
    let mut drag = dragged_to(600.0, 500.0);
    assert_eq!(drag.release(VIEWPORT_HEIGHT), Some(knight()));
    drag.refused();
    assert_eq!(
        drag.offset(knight()),
        Some(DragOffset { x: 0.0, y: -400.0 })
    );
    drag.advance(FALL_BACK_SECONDS * 0.5);
    let halfway = drag.offset(knight()).expect("still falling");
    assert!(halfway.y > -400.0 && halfway.y < 0.0);
    drag.advance(FALL_BACK_SECONDS * 0.5);
    assert_eq!(drag.card(), None);
    assert_eq!(drag.offset(knight()), None);
}

#[test]
fn another_card_is_not_moved() {
    let drag = dragged_to(600.0, 500.0);
    let other = CardId {
        face: CardFace::Development(DevelopmentCard::Monopoly),
        copy: 0,
    };
    assert_eq!(drag.offset(other), None);
}
