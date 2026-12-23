use super::*;

const ACTIVE: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

pub(super) fn hold(
    state: &mut GameState,
    player: PlayerId,
    card: DevelopmentCard,
    bought_on_turn: u64,
) {
    state.players[player.index()]
        .development_cards
        .push(HeldDevelopmentCard {
            card,
            bought_on_turn,
        });
}

fn another_tile(state: &GameState) -> TileId {
    state
        .grid()
        .tiles()
        .find(|&tile| tile != state.board().robber)
        .unwrap()
}

fn end_test_turn(state: &mut GameState) {
    state.phase = Phase::Main;
    let player = state.active_player();
    state.apply(&Action::end_turn(player)).unwrap();
}

#[test]
fn the_full_deck_is_seeded_with_the_standard_counts() {
    let first = game(&THREE, 17);
    let again = game(&THREE, 17);
    let different = game(&THREE, 42);
    assert_eq!(first.development_cards_remaining(), 25);
    assert_eq!(first.development_deck, again.development_deck);
    assert_ne!(first.development_deck, different.development_deck);
    let deck = first.development_deck.as_ref().unwrap();
    for (card, count) in [
        (DevelopmentCard::Knight(Knight::Officer), 5),
        (DevelopmentCard::Knight(Knight::Cowboy), 5),
        (DevelopmentCard::Knight(Knight::Soldier), 4),
        (DevelopmentCard::VictoryPoint, 5),
        (DevelopmentCard::RoadBuilding, 2),
        (DevelopmentCard::YearOfPlenty, 2),
        (DevelopmentCard::Monopoly, 2),
    ] {
        assert_eq!(deck.iter().filter(|&&held| held == card).count(), count);
    }
}

#[test]
fn buying_checks_phase_cost_and_deck_then_moves_a_card_privately() {
    let mut state = main_phase(17);
    let buy = Action::buy_development_card(ACTIVE);
    state.development_deck = Some(vec![DevelopmentCard::Knight(Knight::Officer)]);
    state.phase = Phase::Roll;
    assert_rejected(
        &mut state,
        buy,
        Rejection::WrongPhase { phase: Phase::Roll },
    );
    state.phase = Phase::Main;
    assert_rejected(
        &mut state,
        buy,
        Rejection::CannotAfford {
            cost: DEVELOPMENT_COST,
        },
    );
    give(&mut state, ACTIVE, &DEVELOPMENT_COST);
    let mut bank = *state.bank();
    bank.add_counts(&DEVELOPMENT_COST);
    assert_eq!(
        state.apply(&buy),
        Ok(vec![Event::DevelopmentCardBought { player: ACTIVE }])
    );
    assert_eq!(state.player(ACTIVE).hand, ResourceCounts::default());
    assert_eq!(*state.bank(), bank);
    assert_eq!(state.development_cards_remaining(), 0);
    assert_eq!(
        state.development_cards(ACTIVE),
        &[HeldDevelopmentCard {
            card: DevelopmentCard::Knight(Knight::Officer),
            bought_on_turn: state.turn_number(),
        }]
    );
    assert_rejected(&mut state, buy, Rejection::DevelopmentDeckEmpty);
}

#[test]
fn a_new_knight_is_only_playable_on_the_buyers_next_turn() {
    let mut state = main_phase(17);
    state.development_deck = Some(vec![DevelopmentCard::Knight(Knight::Officer)]);
    give(&mut state, ACTIVE, &DEVELOPMENT_COST);
    state.apply(&Action::buy_development_card(ACTIVE)).unwrap();
    assert_rejected(
        &mut state,
        Action::play_knight(ACTIVE, Knight::Officer),
        Rejection::DevelopmentCardBoughtThisTurn {
            card: DevelopmentCard::Knight(Knight::Officer),
        },
    );
    end_test_turn(&mut state);
    assert_rejected(
        &mut state,
        Action::play_knight(ACTIVE, Knight::Officer),
        Rejection::NotYourTurn { active: OTHER },
    );
    end_test_turn(&mut state);
    end_test_turn(&mut state);
    assert_eq!(state.phase(), Phase::Roll);
    state
        .apply(&Action::play_knight(ACTIVE, Knight::Officer))
        .unwrap();
    assert_eq!(state.knights_played(ACTIVE), 1);
    assert!(state.development_cards(ACTIVE).is_empty());
}

#[test]
fn a_before_roll_knight_uses_move_and_steal_without_discarding() {
    let mut state = main_phase(17);
    state.turn_number = 1;
    state.phase = Phase::Roll;
    hold(
        &mut state,
        ACTIVE,
        DevelopmentCard::Knight(Knight::Officer),
        0,
    );
    let tile = another_tile(&state);
    let corner = state.grid().tile_corners(tile)[0];
    put_settlement(&mut state, OTHER, corner);
    let cards = ResourceCounts {
        wood: 8,
        ..ResourceCounts::default()
    };
    give(&mut state, OTHER, &cards);
    let bank = *state.bank();
    assert_eq!(
        state.apply(&Action::play_knight(ACTIVE, Knight::Officer)),
        Ok(vec![Event::KnightPlayed {
            player: ACTIVE,
            knight: Knight::Officer
        }])
    );
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert_eq!(state.cards_to_discard(OTHER), 0);
    assert_rejected(
        &mut state,
        Action::roll(ACTIVE, dice_totalling(8)),
        Rejection::WrongPhase {
            phase: Phase::Robber(RobberStep::Move),
        },
    );
    state.apply(&Action::move_robber(ACTIVE, tile)).unwrap();
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Steal { tile }));
    let serialized = serde_json::to_string(&state).unwrap();
    let mut restored: GameState = serde_json::from_str(&serialized).unwrap();
    let steal = Action::steal(ACTIVE, OTHER);
    assert_eq!(restored.apply(&steal), state.apply(&steal));
    assert_eq!(restored, state);
    assert_eq!(state.phase(), Phase::Roll);
    assert_eq!(state.player(OTHER).hand.wood, 7);
    assert_eq!(state.player(ACTIVE).hand.wood, 1);
    assert_eq!(*state.bank(), bank);
}

#[test]
fn an_after_roll_knight_resumes_main_and_does_not_unlock_another_card() {
    let mut state = main_phase(17);
    state.turn_number = 1;
    let action = Action::play_knight(ACTIVE, Knight::Officer);
    assert_rejected(
        &mut state,
        action,
        Rejection::DevelopmentCardNotInHand {
            card: DevelopmentCard::Knight(Knight::Officer),
        },
    );
    hold(
        &mut state,
        ACTIVE,
        DevelopmentCard::Knight(Knight::Officer),
        1,
    );
    hold(
        &mut state,
        ACTIVE,
        DevelopmentCard::Knight(Knight::Officer),
        0,
    );
    state.apply(&action).unwrap();
    assert_eq!(state.development_cards(ACTIVE)[0].bought_on_turn, 1);
    let tile = another_tile(&state);
    state.apply(&Action::move_robber(ACTIVE, tile)).unwrap();
    assert_eq!(state.phase(), Phase::Main);
    assert_rejected(&mut state, action, Rejection::DevelopmentCardAlreadyPlayed);
    for _ in 0..3 {
        end_test_turn(&mut state);
    }
    state.apply(&action).unwrap();
}

#[test]
fn largest_army_is_awarded_at_three_and_requires_a_strictly_larger_army_to_pass() {
    let mut state = main_phase(17);
    state.turn_number = 1;
    state.players[ACTIVE.index()].knights_played = 2;
    state.players[OTHER.index()].knights_played = 2;
    hold(
        &mut state,
        ACTIVE,
        DevelopmentCard::Knight(Knight::Officer),
        0,
    );
    hold(
        &mut state,
        OTHER,
        DevelopmentCard::Knight(Knight::Officer),
        0,
    );
    hold(
        &mut state,
        OTHER,
        DevelopmentCard::Knight(Knight::Officer),
        0,
    );
    assert_eq!(state.largest_army_holder(), None);

    let first = state
        .apply(&Action::play_knight(ACTIVE, Knight::Officer))
        .unwrap();
    assert!(first.contains(&Event::LargestArmyChanged { holder: ACTIVE }));
    assert_eq!(state.victory_points(ACTIVE), LARGEST_ARMY_POINTS);
    let tile = another_tile(&state);
    state.apply(&Action::move_robber(ACTIVE, tile)).unwrap();
    end_test_turn(&mut state);

    let tie = state
        .apply(&Action::play_knight(OTHER, Knight::Officer))
        .unwrap();
    assert_eq!(
        tie,
        vec![Event::KnightPlayed {
            player: OTHER,
            knight: Knight::Officer
        }]
    );
    assert_eq!(state.largest_army_holder(), Some(ACTIVE));
    let tile = another_tile(&state);
    state.apply(&Action::move_robber(OTHER, tile)).unwrap();
    for _ in 0..3 {
        end_test_turn(&mut state);
    }

    let passed = state
        .apply(&Action::play_knight(OTHER, Knight::Officer))
        .unwrap();
    assert!(passed.contains(&Event::LargestArmyChanged { holder: OTHER }));
    assert_eq!(state.victory_points(ACTIVE), 0);
    assert_eq!(state.victory_points(OTHER), LARGEST_ARMY_POINTS);
}

#[test]
fn a_bought_victory_point_card_can_win_immediately_without_being_played() {
    let mut state = main_phase(17);
    for id in [53, 51, 49, 47] {
        put_city(&mut state, ACTIVE, CornerId(id));
    }
    put_settlement(&mut state, ACTIVE, CornerId(45));
    state.development_deck = Some(vec![DevelopmentCard::VictoryPoint]);
    give(&mut state, ACTIVE, &DEVELOPMENT_COST);

    let events = state.apply(&Action::buy_development_card(ACTIVE)).unwrap();
    assert_eq!(
        events,
        vec![
            Event::DevelopmentCardBought { player: ACTIVE },
            Event::GameWon {
                player: ACTIVE,
                points: POINTS_TO_WIN
            },
        ]
    );
    assert_eq!(state.victory_points(ACTIVE), POINTS_TO_WIN - 1);
    assert_eq!(state.total_victory_points(ACTIVE), POINTS_TO_WIN);
    assert_eq!(state.phase(), Phase::GameOver { winner: ACTIVE });
    assert_eq!(
        state.development_cards(ACTIVE)[0].card,
        DevelopmentCard::VictoryPoint
    );
}

#[test]
fn saves_from_before_development_cards_can_still_buy_from_a_deterministic_deck() {
    let mut state = main_phase(17);
    give(&mut state, ACTIVE, &DEVELOPMENT_COST);
    let mut saved = serde_json::to_value(&state).unwrap();
    for key in [
        "development_deck",
        "turn_number",
        "played_development_card",
        "largest_army_holder",
        "resume_phase",
    ] {
        saved.as_object_mut().unwrap().remove(key);
    }
    for player in saved["players"].as_array_mut().unwrap() {
        player.as_object_mut().unwrap().remove("development_cards");
        player.as_object_mut().unwrap().remove("knights_played");
    }
    let mut loaded: GameState = serde_json::from_value(saved.clone()).unwrap();
    let mut replay: GameState = serde_json::from_value(saved).unwrap();
    assert_eq!(loaded.development_cards_remaining(), 25);
    let buy = Action::buy_development_card(ACTIVE);
    assert_eq!(loaded.apply(&buy), replay.apply(&buy));
    assert_eq!(loaded.development_cards_remaining(), 24);
    assert_eq!(loaded, replay);
}
