use super::*;
use crate::board_view::hand::CardFace;
use crate::board_view::test_games::after_setup;
use crate::rules::{DevelopmentCard, Knight, Resource, ResourceCounts};

fn wood(copy: u32) -> CardId {
    resource(Resource::Wood, copy)
}

fn sheep(copy: u32) -> CardId {
    resource(Resource::Sheep, copy)
}

fn resource(resource: Resource, copy: u32) -> CardId {
    CardId {
        face: CardFace::Resource(resource),
        copy,
    }
}

fn development(card: DevelopmentCard, copy: u32) -> CardId {
    CardId {
        face: CardFace::Development(card),
        copy,
    }
}

fn knight(copy: u32) -> CardId {
    development(DevelopmentCard::Knight(Knight::Officer), copy)
}

/// The order after `hand` arrived in it.
fn order_of(hand: &[CardId]) -> HandOrder {
    let mut order = HandOrder::default();
    order.follow(hand, &Handled::default());
    order
}

fn offering(offered: &[CardId]) -> Handled {
    Handled {
        offered: offered.to_vec(),
        held: None,
    }
}

#[test]
fn a_new_hand_keeps_the_order_it_comes_in() {
    let hand = [knight(0), wood(0), wood(1), sheep(0)];
    assert_eq!(order_of(&hand).cards, hand);
}

#[test]
fn a_moved_card_takes_its_new_place_and_the_others_close_up() {
    let mut order = order_of(&[wood(0), wood(1), wood(2), sheep(0)]);
    order.arrange(sheep(0), 1);
    assert_eq!(order.cards, [wood(0), sheep(0), wood(1), wood(2)]);
    order.arrange(wood(0), 3);
    assert_eq!(order.cards, [sheep(0), wood(1), wood(2), wood(0)]);
    order.arrange(wood(1), 1);
    assert_eq!(order.cards, [sheep(0), wood(1), wood(2), wood(0)]);
}

#[test]
fn a_moved_card_stays_in_its_group() {
    let monopoly = development(DevelopmentCard::Monopoly, 0);
    let mut order = order_of(&[knight(0), monopoly, wood(0), sheep(0)]);
    order.arrange(knight(0), 3);
    assert_eq!(order.cards, [monopoly, knight(0), wood(0), sheep(0)]);
    order.arrange(sheep(0), 0);
    assert_eq!(order.cards, [monopoly, knight(0), sheep(0), wood(0)]);
}

#[test]
fn a_gained_card_joins_its_kind_and_a_new_kind_joins_the_end_of_its_group() {
    let mut order = order_of(&[knight(0), wood(0), sheep(0)]);
    order.arrange(sheep(0), 1);
    let brick = resource(Resource::Brick, 0);
    let monopoly = development(DevelopmentCard::Monopoly, 0);
    let hand = [
        knight(0),
        monopoly,
        wood(0),
        sheep(0),
        sheep(1),
        sheep(2),
        brick,
    ];
    order.follow(&hand, &Handled::default());
    let expected = [
        knight(0),
        monopoly,
        sheep(0),
        sheep(1),
        sheep(2),
        wood(0),
        brick,
    ];
    assert_eq!(order.cards, expected);
}

#[test]
fn a_gained_knight_joins_the_knights_whatever_its_picture() {
    let monopoly = development(DevelopmentCard::Monopoly, 0);
    let cowboy = development(DevelopmentCard::Knight(Knight::Cowboy), 0);
    let mut order = order_of(&[knight(0), monopoly, wood(0)]);
    order.follow(&[knight(0), monopoly, cowboy, wood(0)], &Handled::default());
    assert_eq!(order.cards, [knight(0), cowboy, monopoly, wood(0)]);
}

#[test]
fn a_first_development_card_goes_in_front_of_the_resources() {
    let mut order = order_of(&[wood(0), sheep(0)]);
    order.follow(&[wood(0), sheep(0), knight(0)], &Handled::default());
    assert_eq!(order.cards, [knight(0), wood(0), sheep(0)]);
}

#[test]
fn the_picked_copies_leave_and_the_others_stay_in_their_places() {
    let mut order = order_of(&[wood(0), wood(1), wood(2), sheep(0)]);
    order.arrange(sheep(0), 1);
    // Now wood 0, sheep, wood 1, wood 2, and the player gives the wood in the middle.
    let kept = order.follow(&[wood(0), wood(1), sheep(0)], &offering(&[wood(1)]));
    assert_eq!(order.cards, [wood(0), sheep(0), wood(1)]);
    assert_eq!(kept.now(wood(0)), Some(wood(0)));
    assert_eq!(kept.now(wood(1)), None);
    assert_eq!(kept.now(wood(2)), Some(wood(1)));
}

#[test]
fn the_oldest_copy_leaves_when_the_player_picked_none() {
    let mut order = order_of(&[knight(0), knight(1), knight(2)]);
    order.arrange(knight(0), 2);
    let kept = order.follow(&[knight(0), knight(1)], &Handled::default());
    assert_eq!(kept.now(knight(0)), None);
    assert_eq!(order.cards, [knight(0), knight(1)]);
}

#[test]
fn a_card_in_the_players_hand_is_the_last_of_its_kind_to_leave() {
    let mut order = order_of(&[wood(0), wood(1)]);
    let holding = Handled {
        offered: Vec::new(),
        held: Some(wood(0)),
    };
    let kept = order.follow(&[wood(0)], &holding);
    assert_eq!(kept.now(wood(0)), Some(wood(0)));
    assert_eq!(kept.now(wood(1)), None);
    assert_eq!(order.follow(&[], &holding).now(wood(0)), None);
}

#[test]
fn a_sorted_hand_has_its_kinds_together_behind_the_development_cards() {
    let monopoly = development(DevelopmentCard::Monopoly, 0);
    let mut order = order_of(&[monopoly, knight(0), sheep(0), wood(0), sheep(1), wood(1)]);
    order.sort();
    let sorted = [knight(0), monopoly, wood(0), wood(1), sheep(0), sheep(1)];
    assert_eq!(order.cards, sorted);
}

#[test]
fn every_player_keeps_their_own_order() {
    let mut state = after_setup(7);
    let (first, second) = (PlayerId(0), PlayerId(1));
    let hand = ResourceCounts {
        wood: 1,
        sheep: 2,
        ..ResourceCounts::default()
    };
    for player in [first, second] {
        state.clear_hand(player);
        state.deal_resources(player, &hand);
    }
    let before = state.clone();
    let mut orders = HandOrders::default();
    for player in [first, second] {
        orders.follow(&state, player, &Handled::default());
    }
    orders.arrange(first, wood(0), 2);
    assert_eq!(orders.cards(&state, first), [sheep(0), sheep(1), wood(0)]);
    assert_eq!(orders.cards(&state, second), [wood(0), sheep(0), sheep(1)]);
    assert_eq!(state, before, "the rules know nothing of it");
}
