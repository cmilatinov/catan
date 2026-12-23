use super::*;
use crate::rules::Knight;

/// A 1280-point wide part of a 1080-point high viewport.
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
fn the_development_cards_are_a_group_on_the_left_with_a_clear_gap() {
    for wheat in [2, 18] {
        let hand = layout(&both_groups(wheat), area(), None);
        assert_eq!(
            hand.cards[0].id.face,
            CardFace::Development(DevelopmentCard::Knight(Knight::Officer))
        );
        assert_eq!(
            hand.cards[1].id.face,
            CardFace::Development(DevelopmentCard::Monopoly)
        );
        assert!(hand.cards[2].id.is_resource());
        let empty = hand.cards[2].slot.min.x - hand.cards[1].slot.max.x;
        assert!(empty > 40.0, "{empty} is empty between the groups");
        let within = hand.cards[1].slot.min.x - hand.cards[0].slot.min.x;
        let after = hand.cards[3].slot.min.x - hand.cards[2].slot.min.x;
        assert!((after - within).abs() < 1e-3, "one step in both groups");
        let last = hand.cards.last().unwrap();
        let sides = hand.cards[0].slot.min.x + last.slot.max.x;
        assert!((sides - 1280.0).abs() < 0.1, "the whole hand is centered");
        assert!(hand.cards[0].slot.min.x >= 0.0);
    }
}

/// A knight and a monopoly card, then `wheat` wheat.
fn both_groups(wheat: u32) -> Vec<CardId> {
    let development = [
        held(DevelopmentCard::Knight(Knight::Officer)),
        held(DevelopmentCard::Monopoly),
    ];
    let resources = ResourceCounts {
        wheat,
        ..ResourceCounts::default()
    };
    hand_cards(&resources, &development)
}

/// `card` held with its center at `x`, just above the hand.
fn held_at(card: CardId, x: f32) -> HeldCard {
    HeldCard {
        id: card,
        centre: UiPoint::new(x, 900.0),
        lean: 0.0,
    }
}

#[test]
fn the_cards_slide_apart_where_a_held_card_lands() {
    let cards = resources(7);
    let rested = layout(&cards, area(), None);
    let over = held_at(cards[1], centre(rested.cards[4].slot).x + 10.0);
    let landing = landing(&cards, area(), over);
    assert_eq!(landing, Some(4));
    let hand = layout_around(&cards, area(), over, landing);
    let rest: Vec<&CardPlacement> = hand.cards.iter().filter(|card| !card.held).collect();
    let ids: Vec<CardId> = rest.iter().map(|card| card.id).collect();
    let mut without = cards.clone();
    without.remove(1);
    assert_eq!(ids, without, "the others keep their order");
    let (before, after) = (rest[3], rest[4]);
    assert_eq!(before.slot, rested.cards[3].slot);
    assert_eq!(after.slot, rested.cards[5].slot);
    let open = after.rect.min.x - before.rect.min.x;
    assert!(open > 2.5 * step(&rested), "{open} is open");
}

#[test]
fn a_held_card_lands_only_within_its_group() {
    let cards = both_groups(3);
    let lands = |card, x| landing(&cards, area(), held_at(card, x)).unwrap();
    assert_eq!(lands(cards[0], 1200.0), 1, "a development card stays left");
    assert_eq!(lands(cards[0], 0.0), 0);
    assert_eq!(lands(cards[4], 0.0), 2, "a resource stays right");
    assert_eq!(lands(cards[2], 1200.0), 4);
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
    let others = hand.cards.iter().filter(|card| !card.hovered);
    assert!(others.clone().all(|card| card.lift == 0.0));
    let rested = layout(&cards, area(), None);
    assert_eq!(rested.cards[2].rect, rested.cards[2].slot);
    assert_eq!(rested.cards[2].lift, 0.0);
}

#[test]
fn a_hovered_card_pushes_its_neighbours_aside_less_the_further_they_are() {
    let cards = resources(7);
    let hand = layout(&cards, area(), Some(cards[2]));
    let push = |index: usize| {
        let card = hand.cards[index];
        card.rect.min.x - card.slot.min.x
    };
    assert!((push(1) + 58.0).abs() < 1e-2);
    assert!((push(3) - 58.0).abs() < 1e-2);
    assert!((push(4) - 29.0).abs() < 1e-2);
    let rested = layout(&cards, area(), None);
    let slots = |hand: &HandLayout| hand.cards.iter().map(|card| card.slot).collect::<Vec<_>>();
    assert_eq!(slots(&hand), slots(&rested), "the slots stand still");
}

#[test]
fn sweeping_the_pointer_passes_the_hover_from_card_to_card_without_flicker() {
    let cards = resources(7);
    let rested = layout(&cards, area(), None);
    let from = rested.cards[0].slot.min.x + 24.0;
    let to = rested.cards[6].slot.max.x - 24.0;
    for y in [950.0, 1000.0, 1079.0] {
        let mut hovered = None;
        let mut seen: Vec<CardId> = Vec::new();
        let mut x = from;
        while x < to {
            let point = UiPoint::new(x, y);
            hovered = layout(&cards, area(), hovered).card_at(point);
            let still = layout(&cards, area(), hovered).card_at(point);
            assert_eq!(
                still, hovered,
                "a resting pointer keeps its card at {point:?}"
            );
            let card = hovered.expect("a card all along the hand");
            if seen.last() != Some(&card) {
                seen.push(card);
            }
            x += 1.0;
        }
        assert_eq!(seen, cards, "each card once, in order, at height {y}");
    }
}

#[test]
fn the_hand_closes_round_a_held_card_and_opens_when_it_returns() {
    let cards = resources(7);
    let held = HeldCard {
        id: cards[3],
        centre: UiPoint::new(500.0, 400.0),
        lean: 0.2,
    };
    let hand = layout_around(&cards, area(), held, None);
    let (out, rest): (Vec<CardPlacement>, Vec<CardPlacement>) =
        hand.cards.iter().partition(|card| card.held);
    let six = layout(&resources(6), area(), None);
    let slots = |cards: &[CardPlacement]| cards.iter().map(|card| card.rect).collect::<Vec<_>>();
    assert_eq!(slots(&rest), slots(&six.cards), "no gap is left");
    assert!(rest.iter().all(|card| card.id != cards[3]));
    let [out] = out.as_slice() else {
        panic!("one held card, found {out:?}");
    };
    assert_eq!(out.id, cards[3]);
    assert_eq!(out.rotation, 0.2);
    assert!((centre(out.rect).x - 500.0).abs() < 0.01);
    assert!((centre(out.rect).y - 400.0).abs() < 0.01);
    assert_eq!(hand.card_at(held.centre), None, "it covers nothing");
    let returned = layout(&cards, area(), None);
    assert_eq!(returned.cards.len(), 7);
    assert!(step(&returned) > 0.0);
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

#[test]
fn a_selection_takes_cards_up_to_the_count_its_dialog_needs() {
    let cards = resources(7);
    let mut selection = Selection::of(2);
    assert_eq!(selection.left(), 2);
    assert!(!selection.is_complete());
    selection.toggle(cards[0]);
    selection.toggle(cards[5]);
    assert!(selection.is_complete());
    assert_eq!(selection.left(), 0);
    selection.toggle(cards[6]);
    assert!(
        !selection.contains(cards[6]),
        "a full selection takes no more"
    );
    assert_eq!(selection.count(), 2);
}

#[test]
fn clicking_a_selected_card_drops_it() {
    let cards = resources(7);
    let mut selection = Selection::of(3);
    selection.toggle(cards[1]);
    selection.toggle(cards[2]);
    selection.toggle(cards[1]);
    assert!(!selection.contains(cards[1]));
    assert!(selection.contains(cards[2]));
    assert_eq!(selection.left(), 2);
}

#[test]
fn a_selection_counts_its_resources() {
    let cards = resources(7);
    let mut selection = Selection::of(3);
    for card in [cards[0], cards[1], cards[2]] {
        selection.toggle(card);
    }
    let expected = ResourceCounts {
        wood: 2,
        wheat: 1,
        ..ResourceCounts::default()
    };
    assert_eq!(selection.resources(), expected);
}

#[test]
fn picking_a_face_selects_its_first_unselected_copy() {
    let cards = resources(7);
    let wood = CardFace::Resource(Resource::Wood);
    let mut selection = Selection::of(3);
    selection.toggle(cards[0]);
    selection.pick(&cards, wood);
    assert!(selection.contains(cards[1]));
    selection.pick(&cards, wood);
    assert_eq!(selection.count(), 2, "the hand has only two wood");
}

#[test]
fn selected_cards_rise_out_of_the_fan_and_take_clicks_there() {
    let cards = resources(7);
    let mut selection = Selection::of(2);
    selection.toggle(cards[3]);
    let hand = layout(&cards, area(), None).selecting(&selection);
    let card = hand.cards[3];
    assert!(card.selected);
    assert!(card.lift > 0.0);
    assert_eq!(
        card.rect.size(),
        card.slot.size(),
        "a selected card is not enlarged"
    );
    assert!(hand
        .cards
        .iter()
        .filter(|card| !card.selected)
        .all(|card| card.lift == 0.0));
    let above_slot = UiPoint::new(centre(card.rect).x, card.rect.min.y + 4.0);
    assert!(above_slot.y < card.slot.min.y);
    assert_eq!(hand.card_at(above_slot), Some(cards[3]));
}

#[test]
fn a_hovered_selected_card_stays_selected_and_enlarged() {
    let cards = resources(7);
    let mut selection = Selection::of(2);
    selection.toggle(cards[3]);
    let hand = layout(&cards, area(), Some(cards[3])).selecting(&selection);
    let card = hand.cards[3];
    assert!(card.selected && card.hovered);
    assert!(card.rect.height() > card.slot.height() * 1.2);
}

#[test]
fn no_card_reaches_above_the_hands_reach() {
    let cards = resources(7);
    let mut selection = Selection::of(1);
    selection.toggle(cards[0]);
    let hand = layout(&cards, area(), Some(cards[2])).selecting(&selection);
    let top = hand
        .cards
        .iter()
        .map(|card| card.rect.min.y)
        .fold(f32::MAX, f32::min);
    assert!(top >= reach(area()) - 0.5);
}

#[test]
fn the_cards_sit_on_one_circle_and_tilt_along_it() {
    for count in [2, 7, 20] {
        let hand = layout(&resources(count), area(), None);
        let middle = area().max.y - metrics::BOTTOM_MARGIN - metrics::CARD_HEIGHT * 0.5;
        for card in &hand.cards {
            let at = centre(card.slot);
            let (sin, cos) = card.rotation.sin_cos();
            assert!((at.x - 640.0 - metrics::ARC_RADIUS * sin).abs() < 0.01);
            assert!((at.y - middle - metrics::ARC_RADIUS * (1.0 - cos)).abs() < 0.01);
        }
    }
    let seven = layout(&resources(7), area(), None);
    let end = seven.cards[6].rotation.to_degrees();
    assert!((13.0..18.0).contains(&end), "the last card tilts {end}");
}

#[test]
fn a_selected_card_rises_along_its_tilt() {
    let cards = resources(7);
    let mut selection = Selection::of(1);
    selection.toggle(cards[6]);
    let hand = layout(&cards, area(), None).selecting(&selection);
    let card = hand.cards[6];
    let from = centre(card.slot);
    let to = centre(card.rect);
    let (sin, cos) = card.rotation.sin_cos();
    assert!((to.x - from.x - metrics::SELECT_LIFT * sin).abs() < 0.01);
    assert!((from.y - to.y - metrics::SELECT_LIFT * cos).abs() < 0.01);
}
