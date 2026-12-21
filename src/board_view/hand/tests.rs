use super::*;

/// The part of a 1920x1080 viewport left of a 640-pixel turn panel.
fn area() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1280.0, 1080.0))
}

fn resources(count: u32) -> Vec<CardId> {
    let hand = ResourceCounts {
        brick: count / 5 + u32::from(count % 5 > 0),
        wood: count / 5 + u32::from(count % 5 > 1),
        sheep: count / 5 + u32::from(count % 5 > 2),
        wheat: count / 5 + u32::from(count % 5 > 3),
        stone: count / 5,
    };
    hand_cards(&hand, &[])
}

fn held(card: DevelopmentCard) -> HeldDevelopmentCard {
    HeldDevelopmentCard {
        card,
        bought_on_turn: 0,
    }
}

fn step(layout: &HandLayout) -> f32 {
    layout.cards[1].slot.min.x - layout.cards[0].slot.min.x
}

#[test]
fn an_empty_hand_lays_out_no_cards() {
    assert!(layout(&[], area(), None).cards.is_empty());
}

#[test]
fn a_single_card_sits_upright_at_the_bottom_centre() {
    let hand = layout(&resources(1), area(), None);
    let card = hand.cards[0];
    assert!((centre(card.rect).x - 640.0).abs() < 0.5);
    assert!(card.rotation.abs() < 1e-3);
    assert!(card.rect.max.y <= 1080.0 && card.rect.max.y > 1000.0);
    assert_eq!(card.lift, 0.0);
}

#[test]
fn every_card_of_a_seven_card_hand_shows_on_its_own_in_a_symmetric_fan() {
    let cards = resources(7);
    let hand = layout(&cards, area(), None);
    assert_eq!(hand.cards.len(), 7);
    let ids: Vec<CardId> = hand.cards.iter().map(|card| card.id).collect();
    assert_eq!(ids, cards);
    for pair in hand.cards.windows(2) {
        assert!(pair[1].slot.min.x > pair[0].slot.min.x);
        assert!(pair[1].rotation > pair[0].rotation);
    }
    let first = hand.cards[0];
    let last = hand.cards[6];
    assert!((first.rotation + last.rotation).abs() < 1e-4);
    assert!(first.rotation < 0.0);
    let middle = hand.cards[3];
    assert!(
        first.slot.min.y > middle.slot.min.y,
        "the ends dip in an arc"
    );
}

#[test]
fn a_twenty_card_hand_squeezes_tighter_and_stays_on_screen() {
    let seven = layout(&resources(7), area(), None);
    let twenty = layout(&resources(20), area(), None);
    assert_eq!(twenty.cards.len(), 20);
    assert!(step(&twenty) < step(&seven));
    assert!(step(&twenty) > 0.0);
    let left = twenty.cards[0].slot.min.x;
    let right = twenty.cards[19].slot.max.x;
    assert!(left >= 0.0 && right <= 1280.0);
}

#[test]
fn the_seven_card_fan_tightens_on_a_narrow_area() {
    let narrow = UiRect::from_min_size(UiPoint::ZERO, UiSize::new(700.0, 1080.0));
    let hand = layout(&resources(7), narrow, None);
    assert!(step(&hand) < step(&layout(&resources(7), area(), None)));
    assert!(hand.cards[6].slot.max.x <= 700.0);
}

#[test]
fn development_cards_follow_the_resources_after_a_gap() {
    let development = [
        held(DevelopmentCard::Knight),
        held(DevelopmentCard::Monopoly),
    ];
    let resources = ResourceCounts {
        wheat: 2,
        ..ResourceCounts::default()
    };
    let cards = hand_cards(&resources, &development);
    assert_eq!(
        cards[2].face,
        CardFace::Development(DevelopmentCard::Knight)
    );
    let hand = layout(&cards, area(), None);
    let within = hand.cards[1].slot.min.x - hand.cards[0].slot.min.x;
    let across = hand.cards[2].slot.min.x - hand.cards[1].slot.min.x;
    let after = hand.cards[3].slot.min.x - hand.cards[2].slot.min.x;
    assert!(across > within + 1.0);
    assert!((after - within).abs() < 1e-3);
}

#[test]
fn copies_of_a_face_get_their_own_ids() {
    let cards = resources(7);
    assert_eq!(cards[0].face, CardFace::Resource(Resource::Wood));
    assert_eq!(cards[0].copy, 0);
    assert_eq!(cards[1].face, CardFace::Resource(Resource::Wood));
    assert_eq!(cards[1].copy, 1);
    assert_ne!(cards[0], cards[1]);
}

#[test]
fn a_hovered_card_lifts_enlarges_and_draws_on_top() {
    let cards = resources(7);
    let hovered = cards[2];
    let hand = layout(&cards, area(), Some(hovered));
    let card = hand.cards[2];
    assert!(card.hovered);
    assert!(card.lift > 0.0);
    assert!(card.rect.height() > card.slot.height() * 1.2);
    assert!(card.rect.width() > card.slot.width() * 1.2);
    assert_eq!(card.rotation, 0.0);
    assert_eq!(hand.paint_order().last().map(|card| card.id), Some(hovered));
    let others = hand.cards.iter().filter(|card| !card.hovered);
    assert!(others.clone().all(|card| card.lift == 0.0));
    let rested = layout(&cards, area(), None);
    assert_eq!(rested.cards[2].rect, rested.cards[2].slot);
    assert_eq!(rested.cards[2].lift, 0.0);
}

#[test]
fn the_pointer_hovers_the_frontmost_card_under_it() {
    let cards = resources(7);
    let hand = layout(&cards, area(), None);
    let card = hand.cards[3];
    let covered = UiPoint::new(card.slot.max.x - 4.0, centre(card.slot).y);
    assert_eq!(
        hand.card_at(covered),
        Some(cards[4]),
        "the next card covers its right edge"
    );
    let overlap = UiPoint::new(card.slot.min.x + 4.0, centre(card.slot).y);
    assert_eq!(hand.card_at(overlap), Some(cards[3]));
    assert_eq!(hand.card_at(UiPoint::new(640.0, 200.0)), None);
}

#[test]
fn a_hovered_card_stays_hovered_over_its_raised_rect_and_leaving_returns_it() {
    let cards = resources(7);
    let rested = layout(&cards, area(), None);
    let pointer = centre(rested.cards[3].slot);
    let hovered = rested.card_at(pointer);
    assert_eq!(hovered, Some(cards[3]));
    let raised = layout(&cards, area(), hovered);
    assert_eq!(raised.card_at(pointer), hovered);
    let over_raised_top = UiPoint::new(pointer.x, raised.cards[3].rect.min.y + 4.0);
    assert_eq!(raised.card_at(over_raised_top), hovered);
    let away = UiPoint::new(640.0, 200.0);
    let left = raised.card_at(away);
    assert_eq!(left, None);
    assert_eq!(layout(&cards, area(), left), rested);
}
