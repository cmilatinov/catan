use super::*;
use crate::board_view::hand::{hand_cards, layout, layout_around, CardFace, HeldCard, Selection};
use crate::board_view::hand_order::{HandOrder, Handled};
use crate::rules::{DevelopmentCard, HeldDevelopmentCard, Knight, Resource, ResourceCounts};

const PLAYER: PlayerId = PlayerId(0);
const FRAME: f32 = 1.0 / 60.0;
const SETTLED: f32 = 0.5;

fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0))
}

/// A knight, `wood` wood and two sheep.
fn cards(wood: u32) -> Vec<CardId> {
    let resources = ResourceCounts {
        wood,
        sheep: 2,
        ..ResourceCounts::default()
    };
    let knight = HeldDevelopmentCard {
        card: DevelopmentCard::Knight(Knight::Officer),
        bought_on_turn: 0,
    };
    hand_cards(&resources, &[knight])
}

fn shown(layout: HandLayout) -> ShownHand {
    ShownHand {
        player: PLAYER,
        layout,
    }
}

fn resting(cards: &[CardId]) -> ShownHand {
    shown(layout(cards, viewport(), None))
}

/// The hand changes to `cards`, and the ones the player held or picked leave first.
fn keep(motion: &mut HandMotion, cards: &[CardId]) {
    let mut order = HandOrder::default();
    if let Some(shown) = &motion.shown {
        let before: Vec<CardId> = shown.layout.cards.iter().map(|card| card.id).collect();
        order.follow(&before, &Handled::default());
    }
    let handled = Handled {
        offered: motion.offered(),
        held: None,
    };
    motion.keep(&order.follow(cards, &handled));
}

/// One frame of `seconds` with `cards` in the hand, laid out as `shown`.
fn frame(motion: &mut HandMotion, cards: &[CardId], shown: ShownHand, seconds: f32) {
    keep(motion, cards);
    motion.show(shown, viewport(), Vec::new());
    motion.advance(seconds);
}

/// Shows `cards` as `shown` for `seconds`, in frames of `rate` a second.
fn play(motion: &mut HandMotion, cards: &[CardId], shown: &ShownHand, seconds: f32, rate: u32) {
    for _ in 0..(seconds * rate as f32).round() as u32 {
        frame(motion, cards, shown.clone(), 1.0 / rate as f32);
    }
}

/// `cards` at rest on the screen.
fn on_screen(cards: &[CardId]) -> HandMotion {
    let mut motion = HandMotion::default();
    frame(&mut motion, cards, resting(cards), FRAME);
    motion
}

/// The biggest distance between where a card is drawn in the two hands.
fn apart(one: &HandMotion, other: &HandMotion) -> f32 {
    let (one, other) = (one.drawn(), other.drawn());
    assert_eq!(one.len(), other.len());
    let distance = |(one, other): (&DrawnCard, &DrawnCard)| {
        let (one, other) = (hand::centre(one.pose.rect), hand::centre(other.pose.rect));
        (one.x - other.x).hypot(one.y - other.y)
    };
    one.iter().zip(&other).map(distance).fold(0.0, f32::max)
}

/// The greatest distance between a drawn card and the place it belongs.
fn off_place(motion: &HandMotion) -> f32 {
    let offset = |card: &MovingCard| {
        let target = Pose::of(&card.target);
        (card.x.value - target.x).hypot(card.y.value - target.y)
    };
    motion.cards.iter().map(offset).fold(0.0, f32::max)
}

fn wood_drawn(motion: &HandMotion) -> usize {
    let wood = CardFace::Resource(Resource::Wood);
    motion.drawn().iter().filter(|c| c.face == wood).count()
}

#[test]
fn a_hand_new_on_the_screen_is_in_place_at_once() {
    let motion = on_screen(&cards(3));
    assert_eq!(motion.drawn().len(), 6);
    assert!(off_place(&motion) < 0.01);
}

#[test]
fn a_hovered_card_springs_up_and_its_neighbours_slide_apart() {
    let cards = cards(3);
    let mut motion = on_screen(&cards);
    let hover = shown(layout(&cards, viewport(), Some(cards[2])));
    frame(&mut motion, &cards, hover.clone(), FRAME);
    let start = off_place(&motion);
    assert!(start > 20.0, "no jump: {start} left after a frame");
    let top = motion.drawn().last().copied().unwrap();
    assert!(top.scale > 1.0 && top.scale < 1.6);
    play(&mut motion, &cards, &hover, SETTLED, 60);
    assert!(off_place(&motion) < 0.5);
    assert!((motion.drawn().last().unwrap().scale - 1.6).abs() < 0.01);
}

#[test]
fn a_change_of_hover_midway_turns_the_cards_without_a_jump() {
    let cards = cards(3);
    let mut motion = on_screen(&cards);
    let hover = |index: usize| shown(layout(&cards, viewport(), Some(cards[index])));
    play(&mut motion, &cards, &hover(2), 0.06, 60);
    let before = motion.cards.clone();
    frame(&mut motion, &cards, hover(3), 0.001);
    for (before, after) in before.iter().zip(&motion.cards) {
        assert!((before.x.value - after.x.value).abs() < 2.0);
        assert!((before.y.value - after.y.value).abs() < 2.0);
    }
}

#[test]
fn the_motion_is_the_same_at_thirty_and_a_hundred_and_forty_four_frames() {
    let cards = cards(3);
    let hover = shown(layout(&cards, viewport(), Some(cards[1])));
    let after = |rate| {
        let mut motion = on_screen(&cards);
        play(&mut motion, &cards, &hover, 0.1, rate);
        play(&mut motion, &cards, &resting(&cards), 0.1, rate);
        motion
    };
    // 144 frames a second do not divide a tenth of a second, so 140 stand in for them.
    assert!(apart(&after(30), &after(140)) < 0.5);
}

#[test]
fn a_held_card_keeps_up_with_the_pointer_the_same_at_any_frame_rate() {
    let cards = cards(3);
    let knight = cards[0];
    let after = |rate: u32| {
        let mut motion = on_screen(&cards);
        for step in 0..=rate / 2 {
            let along = step as f32 / rate as f32;
            let held = HeldCard {
                id: knight,
                centre: UiPoint::new(900.0 + 400.0 * along, 700.0),
                lean: 0.1,
            };
            let hand = shown(layout_around(&cards, viewport(), held, None));
            frame(&mut motion, &cards, hand, 1.0 / rate as f32);
        }
        motion
    };
    let held = after(60);
    let card = held.drawn().last().copied().unwrap();
    let behind = 1100.0 - hand::centre(card.pose.rect).x;
    assert!(behind > 0.0 && behind < 30.0, "{behind} behind");
    assert!((card.pose.rotation - 0.1).abs() < 0.01);
    assert!(apart(&after(30), &after(144)) < 1.0);
}

#[test]
fn a_card_let_go_springs_back_into_its_slot() {
    let cards = cards(3);
    let mut motion = on_screen(&cards);
    let held = HeldCard {
        id: cards[0],
        centre: UiPoint::new(700.0, 500.0),
        lean: 0.3,
    };
    let hand = shown(layout_around(&cards, viewport(), held, None));
    play(&mut motion, &cards, &hand, SETTLED, 60);
    frame(&mut motion, &cards, resting(&cards), FRAME);
    assert!(off_place(&motion) > 100.0, "it does not jump back");
    assert_eq!(motion.drawn().len(), cards.len());
    play(&mut motion, &cards, &resting(&cards), SETTLED, 60);
    assert!(off_place(&motion) < 0.5);
}

#[test]
fn a_played_card_flies_from_where_it_was_held_to_the_table_and_fades() {
    let before = cards(3);
    let mut motion = on_screen(&before);
    let held = HeldCard {
        id: before[0],
        centre: UiPoint::new(700.0, 500.0),
        lean: 0.0,
    };
    let hand = shown(layout_around(&before, viewport(), held, None));
    play(&mut motion, &before, &hand, SETTLED, 60);
    let left = &before[1..];
    frame(&mut motion, left, resting(left), FRAME);
    let played = motion.drawn()[0];
    assert_eq!(played.face, before[0].face);
    assert!((hand::centre(played.pose.rect).x - 700.0).abs() < 20.0);
    play(&mut motion, left, &resting(left), 1.0, 60);
    assert_eq!(motion.drawn().len(), 5);
}

#[test]
fn the_selected_copies_leave_and_the_others_take_their_places() {
    let before = cards(3);
    let mut motion = on_screen(&before);
    let mut selection = Selection::open();
    selection.toggle(before[2]);
    let selected = shown(layout(&before, viewport(), None).selecting(&selection));
    play(&mut motion, &before, &selected, SETTLED, 60);
    let raised = motion.cards[2];
    let after = cards(2);
    keep(&mut motion, &after);
    let [leaving] = motion.leaving.as_slice() else {
        panic!("one card leaves, found {:?}", motion.leaving);
    };
    assert_eq!(leaving.x, raised.x, "the raised copy leaves");
    let ids: Vec<CardId> = motion.cards.iter().map(|card| card.target.id).collect();
    assert_eq!(ids, after);
}

#[test]
fn a_bought_card_flies_in_while_the_others_move_over() {
    let before = cards(2);
    let mut motion = on_screen(&before);
    let after = cards(3);
    frame(&mut motion, &after, resting(&after), FRAME);
    let entering = motion.cards[3];
    assert!(entering.x.value > 1500.0, "it comes in from the side");
    assert!(entering.scale.value < 0.6);
    play(&mut motion, &after, &resting(&after), 2.0 * SETTLED, 60);
    assert!(off_place(&motion) < 0.5);
}

#[test]
fn a_produced_card_is_drawn_once_its_flight_lands_and_at_rest_there() {
    let before = cards(2);
    let mut motion = on_screen(&before);
    let after = cards(3);
    let flying = after[3];
    let step = |motion: &mut HandMotion, awaited: Vec<CardId>| {
        keep(motion, &after);
        motion.show(resting(&after), viewport(), awaited);
        motion.advance(FRAME);
    };
    for _ in 0..30 {
        step(&mut motion, vec![flying]);
        assert_eq!(wood_drawn(&motion), 2, "the flight draws the third");
    }
    assert!(off_place(&motion) < 0.5, "the others made room");
    let landing = motion.place(PLAYER, flying).expect("its place is open");
    step(&mut motion, Vec::new());
    assert_eq!(wood_drawn(&motion), 3);
    let landed = motion.drawn()[3].pose.rect;
    assert!((landed.min.x - landing.rect.min.x).abs() < 0.01);
}

#[test]
fn another_players_hand_appears_in_place_and_only_leaving_cards_go_on() {
    let before = cards(3);
    let mut motion = on_screen(&before);
    keep(&mut motion, &before[1..]);
    motion.cover();
    motion.advance(FRAME);
    assert_eq!(motion.drawn().len(), 1, "only the card given up is drawn");
    let theirs = cards(4);
    let hand = ShownHand {
        player: PlayerId(1),
        ..resting(&theirs)
    };
    motion.show(hand.clone(), viewport(), Vec::new());
    assert_eq!(motion.player(), Some(PlayerId(1)));
    assert!(off_place(&motion) < 0.01);
    let direct = ShownHand {
        player: PLAYER,
        ..resting(&before)
    };
    motion.show(direct, viewport(), Vec::new());
    assert!(off_place(&motion) < 0.01, "a direct swap jumps too");
}

#[test]
fn the_scoreboard_takes_cards_for_a_hand_that_is_not_on_the_screen() {
    let cards = cards(1);
    let mut motion = on_screen(&cards);
    assert!(motion.place(PLAYER, cards[0]).is_some());
    assert_eq!(motion.place(PlayerId(1), cards[0]), None);
    motion.cover();
    assert_eq!(motion.place(PLAYER, cards[0]), None);
}
