use super::*;

const PROPOSER: PlayerId = PlayerId(0);
const RECIPIENT: PlayerId = PlayerId(1);
const BYSTANDER: PlayerId = PlayerId(2);
const GIVE: ResourceCounts = ResourceCounts {
    wood: 2,
    sheep: 1,
    brick: 0,
    wheat: 0,
    stone: 0,
};
const WANT: ResourceCounts = ResourceCounts {
    brick: 3,
    wheat: 1,
    wood: 0,
    sheep: 0,
    stone: 0,
};

fn funded_trade() -> GameState {
    let mut state = main_phase(20);
    give(&mut state, PROPOSER, &GIVE);
    give(&mut state, RECIPIENT, &WANT);
    state
}

fn proposal() -> Action {
    Action::offer_trade(PROPOSER, RECIPIENT, GIVE, WANT)
}

fn open_trade(state: &mut GameState) -> TradeOffer {
    let offer = TradeOffer {
        proposer: PROPOSER,
        recipient: RECIPIENT,
        give: GIVE,
        want: WANT,
    };
    assert_eq!(
        state.apply(&proposal()),
        Ok(vec![Event::TradeOffered { offer }])
    );
    assert_eq!(state.phase(), Phase::TradeResponse { offer });
    assert_eq!(state.pending_trade(), Some(offer));
    offer
}

#[test]
fn opening_an_offer_leaves_cards_alone_and_acceptance_swaps_both_bundles() {
    let mut state = funded_trade();
    let before = state.clone();
    let offer = open_trade(&mut state);
    assert_eq!(state.players(), before.players());
    assert_eq!(state.active_player(), PROPOSER);
    assert!(state.legal_corners().is_empty());
    assert!(state.legal_edges().is_empty());
    assert_eq!(
        state.apply(&Action::accept_trade(RECIPIENT)),
        Ok(vec![Event::TradeAccepted { offer }])
    );
    assert_eq!(state.player(PROPOSER).hand, WANT);
    assert_eq!(state.player(RECIPIENT).hand, GIVE);
    assert_eq!(state.player(BYSTANDER), before.player(BYSTANDER));
    assert_eq!(state.bank(), before.bank());
    assert_eq!(state.rng(), before.rng());
    assert_eq!(state.phase(), Phase::Main);
    assert_eq!(state.pending_trade(), None);
    assert_eq!(state.active_player(), PROPOSER);
    assert!(state.apply(&Action::accept_trade(RECIPIENT)).is_err());
    assert_eq!(state.player(PROPOSER).hand, WANT);
}

#[test]
fn decline_restores_the_entire_state_from_before_the_offer() {
    let mut state = funded_trade();
    let before = state.clone();
    let offer = open_trade(&mut state);
    assert_eq!(
        state.apply(&Action::decline_trade(RECIPIENT)),
        Ok(vec![Event::TradeDeclined { offer }])
    );
    assert_eq!(state, before);
}

#[test]
fn only_the_recipient_can_respond_and_no_other_action_is_allowed() {
    let mut state = funded_trade();
    let offer = open_trade(&mut state);
    for player in [PROPOSER, BYSTANDER] {
        for action in [Action::accept_trade(player), Action::decline_trade(player)] {
            assert_rejected(
                &mut state,
                action,
                Rejection::OnlyTradeRecipientMayRespond {
                    recipient: RECIPIENT,
                },
            );
        }
    }
    assert_rejected(
        &mut state,
        Action::accept_trade(PlayerId(99)),
        Rejection::UnknownPlayer,
    );
    for action in [
        proposal(),
        Action::end_turn(PROPOSER),
        Action::roll(RECIPIENT, dice_totalling(8)),
    ] {
        assert_rejected(
            &mut state,
            action,
            Rejection::WrongPhase {
                phase: Phase::TradeResponse { offer },
            },
        );
    }
}

#[test]
fn offers_require_the_active_player_in_main_and_two_distinct_players() {
    let mut state = funded_trade();
    assert_rejected(
        &mut state,
        Action::offer_trade(RECIPIENT, PROPOSER, WANT, GIVE),
        Rejection::NotYourTurn { active: PROPOSER },
    );
    assert_rejected(
        &mut state,
        Action::offer_trade(PROPOSER, PROPOSER, GIVE, WANT),
        Rejection::TradeWithSelf,
    );
    assert_rejected(
        &mut state,
        Action::offer_trade(PROPOSER, PlayerId(99), GIVE, WANT),
        Rejection::UnknownTradePartner {
            player: PlayerId(99),
        },
    );
    assert_rejected(
        &mut state,
        Action::accept_trade(PROPOSER),
        Rejection::WrongPhase { phase: Phase::Main },
    );
    state.phase = Phase::Roll;
    assert_rejected(
        &mut state,
        proposal(),
        Rejection::WrongPhase { phase: Phase::Roll },
    );
}

#[test]
fn gifts_and_offers_that_swap_the_same_resource_are_rejected() {
    let mut state = funded_trade();
    let empty = ResourceCounts::default();
    for (give, want) in [(GIVE, empty), (empty, WANT)] {
        assert_rejected(
            &mut state,
            Action::offer_trade(PROPOSER, RECIPIENT, give, want),
            Rejection::EmptyTradeSide,
        );
    }
    let mut overlapping = WANT;
    overlapping.wood = 1;
    assert_rejected(
        &mut state,
        Action::offer_trade(PROPOSER, RECIPIENT, GIVE, overlapping),
        Rejection::SameResourceTrade,
    );
}

#[test]
fn both_players_must_have_their_cards_when_the_offer_is_made() {
    for (unfunded, cost) in [(PROPOSER, GIVE), (RECIPIENT, WANT)] {
        let mut state = main_phase(20);
        if unfunded == PROPOSER {
            give(&mut state, RECIPIENT, &WANT);
        } else {
            give(&mut state, PROPOSER, &GIVE);
        }
        assert_rejected(
            &mut state,
            proposal(),
            Rejection::TradeCannotAfford {
                player: unfunded,
                cost,
            },
        );
    }
}

#[test]
fn acceptance_rechecks_each_hand_and_decline_remains_available() {
    for (player, cost, resource) in [
        (PROPOSER, GIVE, Resource::Wood),
        (RECIPIENT, WANT, Resource::Wheat),
    ] {
        let mut state = funded_trade();
        let offer = open_trade(&mut state);
        // Simulate a restored offer whose cards are no longer in the same hands.
        state.players[player.index()].hand.remove(resource, 1);
        state.bank.add(resource, 1);
        assert_rejected(
            &mut state,
            Action::accept_trade(RECIPIENT),
            Rejection::TradeCannotAfford { player, cost },
        );
        assert_eq!(state.pending_trade(), Some(offer));
        assert_eq!(
            state.apply(&Action::decline_trade(RECIPIENT)),
            Ok(vec![Event::TradeDeclined { offer }])
        );
    }
}

#[test]
fn an_off_turn_recipient_cannot_win_by_answering() {
    let mut state = funded_trade();
    for index in 0..4 {
        put_city(&mut state, RECIPIENT, CornerId(index));
    }
    state.longest_road_holder = Some(RECIPIENT);
    assert_eq!(state.victory_points(RECIPIENT), POINTS_TO_WIN);
    let offer = open_trade(&mut state);
    assert_eq!(
        state.apply(&Action::accept_trade(RECIPIENT)),
        Ok(vec![Event::TradeAccepted { offer }])
    );
    assert_eq!(state.phase(), Phase::Main);
    assert_eq!(state.active_player(), PROPOSER);
}

#[test]
fn an_open_offer_its_actions_and_its_event_round_trip_through_serde() {
    let mut state = funded_trade();
    let offer = open_trade(&mut state);
    let saved = serde_json::to_string(&state).unwrap();
    let mut restored: GameState = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored, state);
    for action in [
        proposal(),
        Action::accept_trade(RECIPIENT),
        Action::decline_trade(RECIPIENT),
    ] {
        let saved = serde_json::to_string(&action).unwrap();
        assert_eq!(serde_json::from_str::<Action>(&saved).unwrap(), action);
    }
    let events = restored.apply(&Action::accept_trade(RECIPIENT)).unwrap();
    let saved = serde_json::to_string(&events).unwrap();
    assert_eq!(
        serde_json::from_str::<Vec<Event>>(&saved).unwrap(),
        vec![Event::TradeAccepted { offer }]
    );
}

#[test]
fn the_trade_queries_match_what_apply_accepts() {
    let mut state = funded_trade();
    let empty = ResourceCounts::default();
    assert_eq!(state.check_offer(RECIPIENT, GIVE, WANT), Ok(()));
    assert_eq!(
        state.check_offer(RECIPIENT, GIVE, empty),
        Err(Rejection::EmptyTradeSide)
    );
    assert_eq!(
        state.check_offer(BYSTANDER, GIVE, WANT),
        Err(Rejection::TradeCannotAfford {
            player: BYSTANDER,
            cost: WANT,
        })
    );
    assert_eq!(
        state.check_accept(),
        Err(Rejection::WrongPhase { phase: Phase::Main })
    );
    open_trade(&mut state);
    assert_eq!(state.check_accept(), Ok(()));
    state.players[RECIPIENT.index()]
        .hand
        .remove(Resource::Brick, 1);
    assert_eq!(
        state.check_accept(),
        Err(Rejection::TradeCannotAfford {
            player: RECIPIENT,
            cost: WANT,
        })
    );
}
