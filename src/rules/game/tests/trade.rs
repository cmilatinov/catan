//! Bank and port trades.

use super::super::super::board::{Port, PortKind};
use super::*;

const ME: PlayerId = PlayerId(0);
const OTHER: PlayerId = PlayerId(1);

/// Player 0's main phase on a board with only the ports `kinds`, each on its own coastal
/// edge. Returns the state and the edges, in the order of `kinds`.
fn with_ports(seed: u64, kinds: &[PortKind]) -> (GameState, Vec<EdgeId>) {
    let mut state = main_phase(seed);
    let edges = apart_coastal_edges(&state, kinds.len());
    state.board.ports = kinds
        .iter()
        .zip(&edges)
        .map(|(&kind, &edge)| Port { edge, kind })
        .collect();
    (state, edges)
}

/// `count` coastal edges, far enough apart that no corner of one is on or next to a corner
/// of another, so settlements on each obey the distance rule.
fn apart_coastal_edges(state: &GameState, count: usize) -> Vec<EdgeId> {
    let grid = state.grid();
    let mut near: HashSet<CornerId> = HashSet::new();
    let mut edges = Vec::new();
    for edge in grid.coastal_edges() {
        let corners = grid.edge_corners(edge);
        if edges.len() == count || corners.iter().any(|corner| near.contains(corner)) {
            continue;
        }
        for corner in corners {
            near.insert(corner);
            near.extend(neighbours(grid, corner));
        }
        edges.push(edge);
    }
    assert_eq!(edges.len(), count, "the coast has room for the ports");
    edges
}

/// Puts a settlement of `player` on the first corner of `edge`.
fn settle_port(state: &mut GameState, player: PlayerId, edge: EdgeId) -> CornerId {
    let corner = state.grid().edge_corners(edge)[0];
    put_settlement(state, player, corner);
    corner
}

fn cards(resource: Resource, count: u32) -> ResourceCounts {
    let mut counts = ResourceCounts::default();
    counts.add(resource, count);
    counts
}

fn ratios(brick: u32, wood: u32, sheep: u32, wheat: u32, stone: u32) -> TradeRatios {
    TradeRatios {
        brick,
        wood,
        sheep,
        wheat,
        stone,
    }
}

/// Applies an accepted trade and checks the cards moved between hand and bank.
fn assert_trade(state: &mut GameState, give: Resource, count: u32, receive: Resource) {
    let hand = state.player(ME).hand;
    let bank = *state.bank();
    let events = state
        .apply(&Action::trade_with_bank(ME, give, count, receive))
        .expect("the trade is accepted");
    assert_eq!(
        events,
        vec![Event::BankTraded {
            player: ME,
            gave: give,
            count,
            received: receive,
        }]
    );
    let after = state.player(ME).hand;
    assert_eq!(after.get(give), hand.get(give) - count);
    assert_eq!(after.get(receive), hand.get(receive) + 1);
    assert_eq!(state.bank().get(give), bank.get(give) + count);
    assert_eq!(state.bank().get(receive), bank.get(receive) - 1);
    assert_eq!(state.phase(), Phase::Main);
}

#[test]
fn without_a_port_every_resource_trades_four_for_one() {
    let (mut state, _) = with_ports(1, &[]);
    assert_eq!(state.trade_ratios(ME), ratios(4, 4, 4, 4, 4));
    give(&mut state, ME, &cards(Resource::Wood, 4));
    assert_trade(&mut state, Resource::Wood, 4, Resource::Brick);
}

#[test]
fn a_building_on_a_three_for_one_port_trades_every_resource_three_for_one() {
    let (mut state, edges) = with_ports(2, &[PortKind::Generic]);
    settle_port(&mut state, ME, edges[0]);
    assert_eq!(state.trade_ratios(ME), ratios(3, 3, 3, 3, 3));
    give(&mut state, ME, &cards(Resource::Sheep, 3));
    assert_trade(&mut state, Resource::Sheep, 3, Resource::Stone);
}

#[test]
fn a_city_on_a_port_uses_it_too() {
    let (mut state, edges) = with_ports(3, &[PortKind::Generic]);
    let corner = state.grid().edge_corners(edges[0])[1];
    put_city(&mut state, ME, corner);
    assert_eq!(state.trade_ratios(ME), ratios(3, 3, 3, 3, 3));
}

#[test]
fn a_two_for_one_port_trades_only_its_resource_two_for_one() {
    let (mut state, edges) = with_ports(4, &[PortKind::Special(Resource::Wheat)]);
    settle_port(&mut state, ME, edges[0]);
    assert_eq!(state.trade_ratios(ME), ratios(4, 4, 4, 2, 4));
    give(&mut state, ME, &cards(Resource::Wheat, 2));
    assert_trade(&mut state, Resource::Wheat, 2, Resource::Wood);
}

#[test]
fn the_best_port_wins_for_each_resource() {
    let kinds = [PortKind::Generic, PortKind::Special(Resource::Stone)];
    let (mut state, edges) = with_ports(5, &kinds);
    settle_port(&mut state, ME, edges[0]);
    settle_port(&mut state, ME, edges[1]);
    assert_eq!(state.trade_ratios(ME), ratios(3, 3, 3, 3, 2));
    give(&mut state, ME, &cards(Resource::Stone, 2));
    give(&mut state, ME, &cards(Resource::Brick, 3));
    assert_trade(&mut state, Resource::Stone, 2, Resource::Sheep);
    assert_trade(&mut state, Resource::Brick, 3, Resource::Sheep);
}

#[test]
fn only_the_players_own_buildings_on_the_port_count() {
    let kinds = [PortKind::Generic, PortKind::Special(Resource::Brick)];
    let (mut state, edges) = with_ports(6, &kinds);
    settle_port(&mut state, OTHER, edges[0]);
    settle_port(&mut state, OTHER, edges[1]);
    let inland = state
        .grid()
        .corners()
        .find(|&corner| state.grid().corner_tiles(corner).len() == 3)
        .unwrap();
    put_settlement(&mut state, ME, inland);
    assert_eq!(state.trade_ratios(ME), ratios(4, 4, 4, 4, 4));
    assert_eq!(state.trade_ratios(OTHER), ratios(2, 3, 3, 3, 3));
}

#[test]
fn a_trade_at_another_ratio_than_the_players_is_rejected() {
    let (mut state, edges) = with_ports(7, &[PortKind::Generic, PortKind::Special(Resource::Wood)]);
    settle_port(&mut state, ME, edges[0]);
    settle_port(&mut state, ME, edges[1]);
    give(&mut state, ME, &ResourceCounts::uniform(4));
    for (offered, count, ratio) in [
        (Resource::Brick, 4, 3),
        (Resource::Brick, 2, 3),
        (Resource::Wood, 3, 2),
        (Resource::Wood, 1, 2),
        (Resource::Sheep, 0, 3),
    ] {
        assert_rejected(
            &mut state,
            Action::trade_with_bank(ME, offered, count, Resource::Stone),
            Rejection::WrongTradeRatio { ratio },
        );
    }
    let (mut state, _) = with_ports(7, &[]);
    give(&mut state, ME, &ResourceCounts::uniform(4));
    assert_rejected(
        &mut state,
        Action::trade_with_bank(ME, Resource::Brick, 3, Resource::Stone),
        Rejection::WrongTradeRatio { ratio: 4 },
    );
}

#[test]
fn a_trade_without_the_cards_is_rejected() {
    let (mut state, _) = with_ports(8, &[]);
    give(&mut state, ME, &cards(Resource::Brick, 3));
    assert_rejected(
        &mut state,
        Action::trade_with_bank(ME, Resource::Brick, 4, Resource::Wood),
        Rejection::CannotAfford {
            cost: cards(Resource::Brick, 4),
        },
    );
}

#[test]
fn a_trade_for_a_resource_the_bank_has_run_out_of_is_rejected() {
    let (mut state, _) = with_ports(9, &[]);
    give(&mut state, ME, &cards(Resource::Brick, 4));
    give(&mut state, OTHER, &cards(Resource::Wood, BANK_PER_RESOURCE));
    assert_rejected(
        &mut state,
        Action::trade_with_bank(ME, Resource::Brick, 4, Resource::Wood),
        Rejection::BankOut {
            resource: Resource::Wood,
        },
    );
}

#[test]
fn giving_and_receiving_the_same_resource_is_rejected() {
    let (mut state, _) = with_ports(10, &[]);
    give(&mut state, ME, &cards(Resource::Sheep, 4));
    assert_rejected(
        &mut state,
        Action::trade_with_bank(ME, Resource::Sheep, 4, Resource::Sheep),
        Rejection::SameResourceTrade,
    );
}

#[test]
fn trading_is_only_for_the_active_player_in_the_main_phase() {
    let (mut state, _) = with_ports(11, &[]);
    give(&mut state, ME, &cards(Resource::Brick, 4));
    give(&mut state, OTHER, &cards(Resource::Brick, 4));
    assert_rejected(
        &mut state,
        Action::trade_with_bank(OTHER, Resource::Brick, 4, Resource::Wood),
        Rejection::NotYourTurn { active: ME },
    );
    state.phase = Phase::Roll;
    assert_rejected(
        &mut state,
        Action::trade_with_bank(ME, Resource::Brick, 4, Resource::Wood),
        Rejection::WrongPhase { phase: Phase::Roll },
    );
}

/// Every trade of up to four cards that `apply` accepts gives exactly the queried ratio,
/// on seeded boards with random setups and hands.
#[test]
fn the_ratio_query_matches_the_trades_apply_accepts() {
    for seed in 0..SEEDS {
        let mut state = after_setup(seed);
        state.phase = Phase::Main;
        let mut picks = Rng::new(Seed(seed ^ 0x7ade));
        for resource in Resource::ALL {
            give(&mut state, ME, &cards(resource, picks.below(5)));
        }
        let ratios = state.trade_ratios(ME);
        let hand = state.player(ME).hand;
        for offered in Resource::ALL {
            for receive in Resource::ALL {
                for count in 0..=BANK_RATIO {
                    let action = Action::trade_with_bank(ME, offered, count, receive);
                    let legal = offered != receive
                        && count == ratios.get(offered)
                        && hand.get(offered) >= count;
                    assert_eq!(state.clone().apply(&action).is_ok(), legal, "seed {seed}");
                }
            }
        }
    }
}

#[test]
fn trades_round_trip_through_serde() {
    let action = Action::trade_with_bank(ME, Resource::Wheat, 2, Resource::Stone);
    let json = serde_json::to_string(&action).unwrap();
    assert_eq!(serde_json::from_str::<Action>(&json).unwrap(), action);
    let ratios = ratios(4, 3, 3, 2, 3);
    let json = serde_json::to_string(&ratios).unwrap();
    assert_eq!(serde_json::from_str::<TradeRatios>(&json).unwrap(), ratios);
}
