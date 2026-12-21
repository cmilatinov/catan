use super::*;

const PROPOSER: PlayerId = PlayerId(0);
const FIRST: PlayerId = PlayerId(1);
const SECOND: PlayerId = PlayerId(2);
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
const OFFER: TradeOffer = TradeOffer {
    proposer: PROPOSER,
    give: GIVE,
    want: WANT,
};

/// A main-phase game where the proposer holds what they give and both other players hold
/// what the proposer wants.
fn funded_trade() -> GameState {
    let mut state = main_phase(20);
    give(&mut state, PROPOSER, &GIVE);
    give(&mut state, FIRST, &WANT);
    give(&mut state, SECOND, &WANT);
    state
}

fn proposal() -> Action {
    Action::offer_trade(PROPOSER, GIVE, WANT)
}

fn open_trade(state: &mut GameState) {
    assert_eq!(
        state.apply(&proposal()),
        Ok(vec![Event::TradeOffered { offer: OFFER }])
    );
    assert_eq!(state.phase(), Phase::TradeResponse { offer: OFFER });
    assert_eq!(state.pending_trade(), Some(OFFER));
}

fn answered(player: PlayerId, answer: TradeAnswer) -> Result<Vec<Event>, Rejection> {
    Ok(vec![Event::TradeAnswered { player, answer }])
}

#[test]
fn an_offer_goes_to_every_other_player_who_answer_in_any_order() {
    let mut state = funded_trade();
    let before = state.clone();
    open_trade(&mut state);
    assert_eq!(state.players(), before.players());
    assert_eq!(state.trade_responders_left(), vec![FIRST, SECOND]);
    assert!(state.legal_corners().is_empty());

    assert_eq!(
        state.apply(&Action::accept_trade(SECOND)),
        answered(SECOND, TradeAnswer::Accept)
    );
    assert_eq!(state.trade_responders_left(), vec![FIRST]);
    assert_eq!(
        state.apply(&Action::decline_trade(FIRST)),
        answered(FIRST, TradeAnswer::Decline)
    );
    assert_eq!(state.trade_responders_left(), Vec::new());
    assert_eq!(state.trade_acceptors(), vec![SECOND]);
    assert_eq!(
        state.trade_answers().get(&FIRST),
        Some(&TradeAnswer::Decline)
    );
    assert_eq!(state.players(), before.players(), "answers move no cards");
    assert_eq!(state.phase(), Phase::TradeResponse { offer: OFFER });
}

#[test]
fn the_proposer_picks_one_of_two_acceptors_and_only_they_swap_cards() {
    let mut state = funded_trade();
    let before = state.clone();
    open_trade(&mut state);
    state.apply(&Action::accept_trade(FIRST)).unwrap();
    state.apply(&Action::accept_trade(SECOND)).unwrap();
    assert_eq!(state.trade_acceptors(), vec![FIRST, SECOND]);

    assert_eq!(
        state.apply(&Action::confirm_trade(PROPOSER, SECOND)),
        Ok(vec![Event::TradeAccepted {
            offer: OFFER,
            partner: SECOND
        }])
    );
    assert_eq!(state.player(PROPOSER).hand, WANT);
    assert_eq!(state.player(SECOND).hand, GIVE);
    assert_eq!(state.player(FIRST), before.player(FIRST));
    assert_eq!(state.bank(), before.bank());
    assert_eq!(state.rng(), before.rng());
    assert_eq!(state.phase(), Phase::Main);
    assert_eq!(state.pending_trade(), None);
    assert!(state.trade_answers().is_empty());
    assert_eq!(state.active_player(), PROPOSER);
}

#[test]
fn the_proposer_may_pick_an_acceptor_before_everyone_answers() {
    let mut state = funded_trade();
    open_trade(&mut state);
    state.apply(&Action::accept_trade(FIRST)).unwrap();
    assert!(state.apply(&Action::confirm_trade(PROPOSER, FIRST)).is_ok());
    assert_eq!(state.player(FIRST).hand, GIVE);
}

#[test]
fn cancelling_restores_the_state_from_before_the_offer() {
    let mut state = funded_trade();
    let before = state.clone();
    open_trade(&mut state);
    state.apply(&Action::accept_trade(FIRST)).unwrap();
    state.apply(&Action::decline_trade(SECOND)).unwrap();
    assert_eq!(
        state.apply(&Action::cancel_trade(PROPOSER)),
        Ok(vec![Event::TradeCancelled { offer: OFFER }])
    );
    assert_eq!(state, before);
}

#[test]
fn every_player_answers_once_and_the_proposer_does_not_answer() {
    let mut state = funded_trade();
    open_trade(&mut state);
    for action in [
        Action::accept_trade(PROPOSER),
        Action::decline_trade(PROPOSER),
    ] {
        assert_rejected(&mut state, action, Rejection::ProposerCannotAnswer);
    }
    state.apply(&Action::decline_trade(FIRST)).unwrap();
    for action in [Action::accept_trade(FIRST), Action::decline_trade(FIRST)] {
        assert_rejected(&mut state, action, Rejection::TradeAlreadyAnswered);
    }
    assert_rejected(
        &mut state,
        Action::accept_trade(PlayerId(99)),
        Rejection::UnknownPlayer,
    );
}

#[test]
fn only_the_proposer_picks_and_only_a_player_who_accepted() {
    let mut state = funded_trade();
    open_trade(&mut state);
    state.apply(&Action::decline_trade(FIRST)).unwrap();
    state.apply(&Action::accept_trade(SECOND)).unwrap();
    for action in [
        Action::confirm_trade(SECOND, SECOND),
        Action::cancel_trade(FIRST),
    ] {
        assert_rejected(
            &mut state,
            action,
            Rejection::OnlyProposerMayChoose { proposer: PROPOSER },
        );
    }
    assert_rejected(
        &mut state,
        Action::confirm_trade(PROPOSER, FIRST),
        Rejection::PartnerHasNotAccepted { partner: FIRST },
    );
    assert_rejected(
        &mut state,
        Action::confirm_trade(PROPOSER, PROPOSER),
        Rejection::TradeWithSelf,
    );
    assert_rejected(
        &mut state,
        Action::confirm_trade(PROPOSER, PlayerId(99)),
        Rejection::UnknownTradePartner {
            player: PlayerId(99),
        },
    );
}

#[test]
fn no_other_action_is_allowed_while_an_offer_is_open() {
    let mut state = funded_trade();
    open_trade(&mut state);
    for action in [
        proposal(),
        Action::end_turn(PROPOSER),
        Action::roll(FIRST, dice_totalling(8)),
    ] {
        assert_rejected(
            &mut state,
            action,
            Rejection::WrongPhase {
                phase: Phase::TradeResponse { offer: OFFER },
            },
        );
    }
}

#[test]
fn offers_need_the_active_player_in_the_main_phase() {
    let mut state = funded_trade();
    assert_rejected(
        &mut state,
        Action::offer_trade(FIRST, WANT, GIVE),
        Rejection::NotYourTurn { active: PROPOSER },
    );
    for action in [Action::accept_trade(FIRST), Action::decline_trade(FIRST)] {
        let rejection = Rejection::NotYourTurn { active: PROPOSER };
        assert_rejected(&mut state, action, rejection);
    }
    for action in [
        Action::confirm_trade(PROPOSER, FIRST),
        Action::cancel_trade(PROPOSER),
    ] {
        let rejection = Rejection::WrongPhase { phase: Phase::Main };
        assert_rejected(&mut state, action, rejection);
    }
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
            Action::offer_trade(PROPOSER, give, want),
            Rejection::EmptyTradeSide,
        );
    }
    let mut overlapping = WANT;
    overlapping.wood = 1;
    assert_rejected(
        &mut state,
        Action::offer_trade(PROPOSER, GIVE, overlapping),
        Rejection::SameResourceTrade,
    );
}

#[test]
fn the_proposer_must_hold_their_cards_when_offering_and_an_acceptor_when_accepting() {
    let mut state = main_phase(20);
    give(&mut state, FIRST, &WANT);
    assert_rejected(
        &mut state,
        proposal(),
        Rejection::TradeCannotAfford {
            player: PROPOSER,
            cost: GIVE,
        },
    );
    give(&mut state, PROPOSER, &GIVE);
    open_trade(&mut state);
    assert_rejected(
        &mut state,
        Action::accept_trade(SECOND),
        Rejection::TradeCannotAfford {
            player: SECOND,
            cost: WANT,
        },
    );
    assert_eq!(
        state.apply(&Action::decline_trade(SECOND)),
        answered(SECOND, TradeAnswer::Decline)
    );
    assert!(state.apply(&Action::accept_trade(FIRST)).is_ok());
}

#[test]
fn the_pick_rechecks_both_hands() {
    for (player, cost, resource) in [
        (PROPOSER, GIVE, Resource::Wood),
        (FIRST, WANT, Resource::Wheat),
    ] {
        let mut state = funded_trade();
        open_trade(&mut state);
        state.apply(&Action::accept_trade(FIRST)).unwrap();
        // Simulate a restored offer whose cards are no longer in the same hands.
        state.players[player.index()].hand.remove(resource, 1);
        state.bank.add(resource, 1);
        assert_rejected(
            &mut state,
            Action::confirm_trade(PROPOSER, FIRST),
            Rejection::TradeCannotAfford { player, cost },
        );
        assert_eq!(
            state.apply(&Action::cancel_trade(PROPOSER)),
            Ok(vec![Event::TradeCancelled { offer: OFFER }])
        );
    }
}

#[test]
fn an_off_turn_partner_cannot_win_by_trading() {
    let mut state = funded_trade();
    for index in 0..4 {
        put_city(&mut state, FIRST, CornerId(index));
    }
    state.longest_road_holder = Some(FIRST);
    assert_eq!(state.victory_points(FIRST), POINTS_TO_WIN);
    open_trade(&mut state);
    state.apply(&Action::accept_trade(FIRST)).unwrap();
    assert!(state.apply(&Action::confirm_trade(PROPOSER, FIRST)).is_ok());
    assert_eq!(state.phase(), Phase::Main);
    assert_eq!(state.active_player(), PROPOSER);
}

#[test]
fn an_open_offer_with_answers_its_actions_and_its_events_round_trip_through_serde() {
    let mut state = funded_trade();
    open_trade(&mut state);
    state.apply(&Action::accept_trade(FIRST)).unwrap();
    let saved = serde_json::to_string(&state).unwrap();
    let mut restored: GameState = serde_json::from_str(&saved).unwrap();
    assert_eq!(restored, state);
    for action in [
        proposal(),
        Action::accept_trade(FIRST),
        Action::decline_trade(FIRST),
        Action::confirm_trade(PROPOSER, FIRST),
        Action::cancel_trade(PROPOSER),
    ] {
        let saved = serde_json::to_string(&action).unwrap();
        assert_eq!(serde_json::from_str::<Action>(&saved).unwrap(), action);
    }
    let mut events = restored.apply(&Action::decline_trade(SECOND)).unwrap();
    events.extend(
        restored
            .apply(&Action::confirm_trade(PROPOSER, FIRST))
            .unwrap(),
    );
    let saved = serde_json::to_string(&events).unwrap();
    assert_eq!(serde_json::from_str::<Vec<Event>>(&saved).unwrap(), events);
}

#[test]
fn the_trade_queries_match_what_apply_accepts() {
    let mut state = funded_trade();
    let empty = ResourceCounts::default();
    assert_eq!(state.check_offer(GIVE, WANT), Ok(()));
    assert_eq!(
        state.check_offer(GIVE, empty),
        Err(Rejection::EmptyTradeSide)
    );
    assert_eq!(
        state.check_confirm(FIRST),
        Err(Rejection::WrongPhase { phase: Phase::Main })
    );
    open_trade(&mut state);
    assert_eq!(state.check_accept(FIRST), Ok(()));
    assert_eq!(
        state.check_confirm(FIRST),
        Err(Rejection::PartnerHasNotAccepted { partner: FIRST })
    );
    state.apply(&Action::accept_trade(FIRST)).unwrap();
    assert_eq!(state.check_confirm(FIRST), Ok(()));
    state.players[SECOND.index()]
        .hand
        .remove(Resource::Brick, 1);
    assert_eq!(
        state.check_accept(SECOND),
        Err(Rejection::TradeCannotAfford {
            player: SECOND,
            cost: WANT,
        })
    );
}
