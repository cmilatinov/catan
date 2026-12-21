//! Offers open to every player and simultaneous discards, played across machines.

use crate::rules::{
    Event, GameState, Phase, Resource, ResourceCounts, RobberStep, TradeAnswer, TradeOffer,
};

use super::*;

/// Totals rolled turn after turn while hands fill up, never a 7.
const TOTALS: [u32; 10] = [6, 8, 5, 9, 4, 10, 3, 11, 2, 12];
/// More turns than any seeded game needs to fill the hands the tests ask for.
const MAX_TURNS: usize = 200;
/// A hand over this many cards discards on a 7.
const DISCARD_LIMIT: u32 = 7;

/// Two dice showing `total`.
fn dice(total: u32) -> Dice {
    let first = (total - 1).min(6);
    Dice {
        first,
        second: total - first,
    }
}

/// Plays setup, then rolls and ends turns until a roll leaves the game in a state where
/// `ready` holds, in the main phase of that turn.
fn play_until(table: &mut Table, ready: impl Fn(&GameState) -> bool) {
    table.play_setup();
    for turn in 0..MAX_TURNS {
        let active = table.host_state().game().active_player();
        let total = TOTALS[turn % TOTALS.len()];
        table.request(Action::roll(active, dice(total)), None);
        table.settle();
        assert_eq!(table.host_state().game().phase(), Phase::Main);
        if ready(table.host_state().game()) {
            table.take_notices();
            return;
        }
        table.request(Action::end_turn(active), None);
        table.settle();
    }
    panic!("no game state within {MAX_TURNS} turns");
}

/// One card the active player can give and one of another resource both other players
/// hold, if there are such cards.
fn trade_terms(game: &GameState) -> Option<(Resource, Resource)> {
    let active = game.active_player();
    let holds = |player: PlayerId, resource| game.player(player).hand.get(resource) > 0;
    let others: Vec<PlayerId> = [HOST, ALICE, BOB]
        .into_iter()
        .filter(|&player| player != active)
        .collect();
    Resource::ALL.into_iter().find_map(|give| {
        let want = Resource::ALL
            .into_iter()
            .find(|&want| want != give && others.iter().all(|&player| holds(player, want)))?;
        holds(active, give).then_some((give, want))
    })
}

fn one(resource: Resource) -> ResourceCounts {
    let mut counts = ResourceCounts::default();
    counts.add(resource, 1);
    counts
}

fn over_limit(game: &GameState) -> usize {
    game.players()
        .iter()
        .filter(|player| player.hand.total() > DISCARD_LIMIT)
        .count()
}

#[test]
fn an_offer_reaches_everyone_and_the_proposer_picks_one_of_two_acceptors() {
    let mut table = Table::started();
    play_until(&mut table, |game| trade_terms(game).is_some());
    let game = table.host_state().game().clone();
    let proposer = game.active_player();
    let (give, want) = trade_terms(&game).unwrap();
    let acceptors: Vec<PlayerId> = [HOST, ALICE, BOB]
        .into_iter()
        .filter(|&player| player != proposer)
        .collect();
    let partner = acceptors[1];

    table.request(Action::offer_trade(proposer, one(give), one(want)), None);
    table.settle();
    let offer = TradeOffer {
        proposer,
        give: one(give),
        want: one(want),
    };
    for state in [&table.alice.client, &table.bob.client].map(|client| client.match_state()) {
        assert_eq!(state.unwrap().game().pending_trade(), Some(offer));
    }
    // The second acceptor answers first: answers arrive in any order.
    for &player in acceptors.iter().rev() {
        table.request(Action::accept_trade(player), None);
        table.settle();
    }
    table.request(Action::confirm_trade(proposer, partner), None);
    table.settle();

    table.assert_in_sync();
    let notices = table.take_notices();
    for machine in [&notices.host, &notices.alice, &notices.bob] {
        assert!(refusals(machine).is_empty());
        let events: Vec<Event> = machine
            .iter()
            .flat_map(|notice| match notice {
                Notice::Applied { events, .. } => events.clone(),
                _ => Vec::new(),
            })
            .collect();
        assert_eq!(
            events,
            vec![
                Event::TradeOffered { offer },
                Event::TradeAnswered {
                    player: acceptors[1],
                    answer: TradeAnswer::Accept
                },
                Event::TradeAnswered {
                    player: acceptors[0],
                    answer: TradeAnswer::Accept
                },
                Event::TradeAccepted { offer, partner },
            ]
        );
    }
    let after = table.host_state().game();
    let hand =
        |state: &GameState, player: PlayerId, resource| state.player(player).hand.get(resource);
    assert_eq!(hand(after, partner, give), hand(&game, partner, give) + 1);
    assert_eq!(hand(after, partner, want) + 1, hand(&game, partner, want));
    assert_eq!(
        after.player(acceptors[0]).hand,
        game.player(acceptors[0]).hand
    );
}

#[test]
fn everyone_over_seven_discards_at_once_in_any_order_then_the_robber_moves() {
    let mut table = Table::started();
    play_until(&mut table, |game| over_limit(game) >= 2);
    let active = table.host_state().game().active_player();
    table.request(Action::end_turn(active), None);
    table.settle();
    let roller = table.host_state().game().active_player();
    table.request(Action::roll(roller, dice(7)), None);
    table.settle();

    let game = table.host_state().game().clone();
    assert_eq!(game.phase(), Phase::Robber(RobberStep::Discard));
    let discarding = game.discarding_players();
    assert!(discarding.len() >= 2, "{discarding:?}");
    // Every discard is sent before the host handles any, last seat first.
    for &player in discarding.iter().rev() {
        let hand = game.player(player).hand;
        let mut owed = game.cards_to_discard(player);
        let mut cards = ResourceCounts::default();
        for resource in Resource::ALL {
            let take = hand.get(resource).min(owed);
            cards.add(resource, take);
            owed -= take;
        }
        table.request(Action::discard(player, cards), None);
    }
    table.settle();

    table.assert_in_sync();
    let notices = table.take_notices();
    for machine in [&notices.host, &notices.alice, &notices.bob] {
        assert!(refusals(machine).is_empty());
    }
    let after = table.host_state().game();
    assert_eq!(after.phase(), Phase::Robber(RobberStep::Move));
    for &player in &discarding {
        let held = game.player(player).hand.total();
        assert_eq!(after.player(player).hand.total(), held - held / 2);
    }
}
