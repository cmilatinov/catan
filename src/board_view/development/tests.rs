use super::*;
use crate::board_view::test_games::{after_setup, play_out_robber, play_until};
use crate::rules::{PlayerColour, RobberStep, Seed};

/// A main-phase game past the first turn, so a card dealt as bought on an earlier turn
/// is playable.
fn later_main_phase() -> GameState {
    play_until(after_setup(7), |state| {
        state.phase() == Phase::Main && state.turn_number() > 0
    })
    .expect("a main phase past the first turn")
}

/// A main-phase game whose active player holds `card`, bought on the turn before.
fn holding(card: DevelopmentCard) -> GameState {
    let mut state = later_main_phase();
    let player = state.active_player();
    state.deal_development_card(player, card, state.turn_number() - 1);
    state
}

fn opened(state: &mut GameState) -> DevelopmentDialog {
    let mut dialog = DevelopmentDialog::default();
    dialog.handle(state, DevelopmentClick::Open);
    assert_eq!(dialog.view, DialogView::Hand);
    dialog
}

fn held(state: &GameState) -> Vec<HeldKind> {
    HeldKind::of(state, state.active_player())
}

#[test]
fn every_button_id_is_distinct() {
    let ids: Vec<_> = DevelopmentClick::all().map(DevelopmentClick::id).collect();
    let mut unique = ids.clone();
    unique.sort();
    unique.dedup();
    assert_eq!(unique.len(), ids.len());
}

#[test]
fn the_dialog_opens_only_before_or_after_rolling() {
    let mut rolling = after_setup(7);
    assert_eq!(rolling.phase(), Phase::Roll);
    let mut dialog = DevelopmentDialog::default();
    dialog.handle(&mut rolling, DevelopmentClick::Open);
    assert!(dialog.is_open());

    let colours = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
    let mut setup = GameState::new(&colours, Seed(7)).expect("three distinct colours");
    let mut closed = DevelopmentDialog::default();
    closed.handle(&mut setup, DevelopmentClick::Open);
    assert!(!closed.is_open());
}

#[test]
fn buying_takes_the_cost_and_is_refused_without_it_or_from_an_empty_deck() {
    let mut state = later_main_phase();
    let player = state.active_player();
    let mut dialog = opened(&mut state);
    let poor = state.check(&Action::buy_development_card(player));
    if state.player(player).hand.covers(&DEVELOPMENT_COST) {
        assert_eq!(poor, Ok(()));
    } else {
        assert_eq!(
            buy_refusal(poor.unwrap_err()),
            "Not enough cards to buy one."
        );
        dialog.handle(&mut state, DevelopmentClick::Buy);
        assert!(state.development_cards(player).is_empty());
    }

    while state.development_cards_remaining() > 0 {
        state.deal_resources(player, &DEVELOPMENT_COST);
        let hand = state.player(player).hand;
        dialog.handle(&mut state, DevelopmentClick::Buy);
        let mut paid = hand;
        paid.remove_counts(&DEVELOPMENT_COST);
        assert_eq!(state.player(player).hand, paid);
    }
    assert_eq!(state.development_cards(player).len(), 25);
    state.deal_resources(player, &DEVELOPMENT_COST);
    let empty = state.check(&Action::buy_development_card(player));
    assert_eq!(buy_refusal(empty.unwrap_err()), "The deck is empty.");
    dialog.handle(&mut state, DevelopmentClick::Buy);
    assert_eq!(state.development_cards(player).len(), 25);
}

#[test]
fn a_card_bought_this_turn_is_shown_but_not_playable() {
    let mut state = later_main_phase();
    let player = state.active_player();
    state.deal_development_card(player, DevelopmentCard::Knight, state.turn_number());
    let kind = held(&state)[0];
    assert_eq!(
        kind,
        HeldKind {
            card: DevelopmentCard::Knight,
            ready: 0,
            new: 1,
        }
    );
    assert_eq!(play_note(&state, kind), "Playable next turn");
    let mut dialog = opened(&mut state);
    dialog.handle(&mut state, DevelopmentClick::Play(DevelopmentCard::Knight));
    assert_eq!(dialog.view, DialogView::Hand);
    assert_eq!(state.knights_played(player), 0);
}

#[test]
fn a_knight_hands_over_to_the_robber_move() {
    let mut state = holding(DevelopmentCard::Knight);
    let player = state.active_player();
    let mut dialog = opened(&mut state);
    dialog.handle(&mut state, DevelopmentClick::Play(DevelopmentCard::Knight));
    assert!(!dialog.is_open());
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert_eq!(state.knights_played(player), 1);
    assert!(state.rolled_this_turn());
}

#[test]
fn a_knight_before_rolling_leaves_the_turn_unrolled() {
    let mut state = later_main_phase();
    state
        .apply(&Action::end_turn(state.active_player()))
        .expect("the turn ends");
    assert_eq!(state.phase(), Phase::Roll);
    let player = state.active_player();
    state.deal_development_card(player, DevelopmentCard::Knight, state.turn_number() - 1);
    assert!(state.last_roll().is_some());
    let mut dialog = opened(&mut state);
    dialog.handle(&mut state, DevelopmentClick::Play(DevelopmentCard::Knight));
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert!(!state.rolled_this_turn());
    play_out_robber(&mut state);
    assert_eq!(state.phase(), Phase::Roll);
}

#[test]
fn road_building_hands_over_to_free_road_placement() {
    let mut state = holding(DevelopmentCard::RoadBuilding);
    let mut dialog = opened(&mut state);
    dialog.handle(
        &mut state,
        DevelopmentClick::Play(DevelopmentCard::RoadBuilding),
    );
    assert!(!dialog.is_open());
    assert!(matches!(state.phase(), Phase::RoadBuilding { .. }));
}

#[test]
fn year_of_plenty_takes_the_picked_cards_up_to_its_count() {
    let mut state = holding(DevelopmentCard::YearOfPlenty);
    let player = state.active_player();
    let hand = state.player(player).hand;
    let mut dialog = opened(&mut state);
    dialog.handle(
        &mut state,
        DevelopmentClick::Play(DevelopmentCard::YearOfPlenty),
    );
    for click in [
        DevelopmentClick::Take,
        DevelopmentClick::Pick(Resource::Wheat),
        DevelopmentClick::Pick(Resource::Stone),
        DevelopmentClick::Pick(Resource::Stone),
        DevelopmentClick::Unpick(Resource::Wheat),
        DevelopmentClick::Pick(Resource::Wheat),
        DevelopmentClick::Pick(Resource::Wood),
    ] {
        dialog.handle(&mut state, click);
    }
    let mut picked = ResourceCounts::default();
    picked.add(Resource::Wheat, 1);
    picked.add(Resource::Stone, 1);
    assert_eq!(dialog.view, DialogView::YearOfPlenty { picked });

    dialog.handle(&mut state, DevelopmentClick::Take);
    assert!(!dialog.is_open());
    let mut expected = hand;
    expected.add_counts(&picked);
    assert_eq!(state.player(player).hand, expected);
}

#[test]
fn back_leaves_a_picker_keeping_the_card() {
    let mut state = holding(DevelopmentCard::Monopoly);
    let mut dialog = opened(&mut state);
    dialog.handle(
        &mut state,
        DevelopmentClick::Play(DevelopmentCard::Monopoly),
    );
    assert_eq!(dialog.view, DialogView::Monopoly);
    dialog.handle(&mut state, DevelopmentClick::Back);
    assert_eq!(dialog.view, DialogView::Hand);
    assert_eq!(held(&state)[0].ready, 1);
}

#[test]
fn monopoly_takes_every_card_of_the_named_resource_and_says_how_many() {
    let mut state = holding(DevelopmentCard::Monopoly);
    let player = state.active_player();
    let others: u32 = (0..state.players().len())
        .map(PlayerId::from_index)
        .filter(|&other| other != player)
        .map(|other| state.player(other).hand.get(Resource::Wood))
        .sum();
    let before = state.player(player).hand.get(Resource::Wood);
    let mut dialog = opened(&mut state);
    dialog.handle(
        &mut state,
        DevelopmentClick::Play(DevelopmentCard::Monopoly),
    );
    dialog.handle(&mut state, DevelopmentClick::Pick(Resource::Wood));
    assert_eq!(
        dialog.view,
        DialogView::MonopolyTaken {
            resource: Resource::Wood,
            count: others,
        }
    );
    assert_eq!(
        state.player(player).hand.get(Resource::Wood),
        before + others
    );
    dialog.handle(&mut state, DevelopmentClick::Close);
    assert!(!dialog.is_open());
}

#[test]
fn only_one_card_is_played_a_turn() {
    let mut state = holding(DevelopmentCard::Monopoly);
    let player = state.active_player();
    state.deal_development_card(player, DevelopmentCard::RoadBuilding, 0);
    let mut dialog = opened(&mut state);
    dialog.handle(
        &mut state,
        DevelopmentClick::Play(DevelopmentCard::Monopoly),
    );
    dialog.handle(&mut state, DevelopmentClick::Pick(Resource::Brick));
    let road_building = held(&state)[0];
    assert_eq!(road_building.card, DevelopmentCard::RoadBuilding);
    assert_eq!(play_note(&state, road_building), "One card a turn");
    assert!(state.playable_development_cards().is_empty());
}

#[test]
fn victory_points_are_never_played() {
    let mut state = holding(DevelopmentCard::VictoryPoint);
    let kind = held(&state)[0];
    assert_eq!(play_note(&state, kind), "Counts at the end");
    let mut dialog = opened(&mut state);
    dialog.handle(
        &mut state,
        DevelopmentClick::Play(DevelopmentCard::VictoryPoint),
    );
    assert_eq!(dialog.view, DialogView::Hand);
    assert_eq!(held(&state), vec![kind]);
}

#[test]
fn the_dialog_closes_when_the_turn_ends_so_the_next_player_never_sees_it() {
    let mut state = holding(DevelopmentCard::Knight);
    let player = state.active_player();
    let mut dialog = opened(&mut state);
    state.apply(&Action::end_turn(player)).expect("main phase");
    assert_eq!(state.phase(), Phase::Roll);
    dialog.follow(&state);
    assert!(!dialog.is_open());
}
