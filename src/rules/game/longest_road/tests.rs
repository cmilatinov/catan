//! Longest Road tests. Roads are laid around single tiles: a tile's edges `i` and `i + 1`
//! meet at its corner `i + 1`, so a run of a tile's edges is a road along its rim, and a
//! spur is the third edge at one of its corners, pointing away from the tile.

use super::super::super::hex::{Axial, CornerId, EdgeId, HexGrid, TileId};
use super::super::super::rng::Seed;
use super::super::{
    Action, BuildingKind, Event, GameState, Phase, PlayerColour, PlayerId, ResourceCounts,
    ROAD_COST, SETTLEMENT_COST,
};
use super::LONGEST_ROAD_POINTS;

const RED: PlayerId = PlayerId(0);
const BLUE: PlayerId = PlayerId(1);
const GREEN: PlayerId = PlayerId(2);

/// A three-player game in the main phase of `active`'s turn, with nothing on the board.
fn main_phase(active: PlayerId) -> GameState {
    let colours = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
    let mut state = GameState::new(&colours, Seed(19)).expect("a valid new game");
    state.phase = Phase::Main;
    state.active = active;
    state
}

/// The tile at `(q, r)`. The tests use the middle tile and two tiles two steps from it on
/// opposite sides, so no two of them share a corner.
fn tile(q: i32, r: i32) -> TileId {
    HexGrid::standard().tile_at(Axial::new(q, r)).unwrap()
}

fn centre() -> TileId {
    tile(0, 0)
}

fn far_east() -> TileId {
    tile(2, -2)
}

fn far_west() -> TileId {
    tile(-2, 2)
}

/// Lays `player`'s roads on the rim edges `edges` of `tile`, without the build rules.
fn put_rim(state: &mut GameState, player: PlayerId, tile: TileId, edges: std::ops::Range<usize>) {
    let rim = state.grid().tile_edges(tile);
    for index in edges {
        state.place_road(player, rim[index]);
    }
}

/// The edge at `tile`'s corner `index` that is not on the tile's rim.
fn spur(state: &GameState, tile: TileId, index: usize) -> EdgeId {
    let corner = state.grid().tile_corners(tile)[index];
    let rim = state.grid().tile_edges(tile);
    *state
        .grid()
        .corner_edges(corner)
        .iter()
        .find(|edge| !rim.contains(edge))
        .unwrap()
}

fn corner(state: &GameState, tile: TileId, index: usize) -> CornerId {
    state.grid().tile_corners(tile)[index]
}

fn give(state: &mut GameState, player: PlayerId, cards: &ResourceCounts) {
    state.bank.remove_counts(cards);
    state.players[player.index()].hand.add_counts(cards);
}

#[test]
fn a_branch_counts_only_the_longest_way_through_it() {
    let mut state = main_phase(RED);
    let tile = centre();
    // A T: the rim from corner 0 to corner 3, and a spur off corner 1.
    put_rim(&mut state, RED, tile, 0..3);
    state.place_road(RED, spur(&state, tile, 1));
    assert_eq!(state.road_length(RED), 3);
    assert_eq!(state.longest_trail(RED).len(), 3);
    assert_eq!(state.road_length(BLUE), 0);
}

#[test]
fn a_loop_counts_every_edge_once() {
    let mut state = main_phase(RED);
    let tile = centre();
    put_rim(&mut state, RED, tile, 0..6);
    assert_eq!(state.road_length(RED), 6);

    // A spur adds one; a second spur cannot be reached without reusing an edge.
    state.place_road(RED, spur(&state, tile, 0));
    assert_eq!(state.road_length(RED), 7);
    state.place_road(RED, spur(&state, tile, 3));
    assert_eq!(state.road_length(RED), 7);
}

#[test]
fn the_longest_trail_is_a_connected_run_of_the_players_roads() {
    let mut state = main_phase(RED);
    let tile = centre();
    put_rim(&mut state, RED, tile, 0..4);
    state.place_road(RED, spur(&state, tile, 0));
    let trail = state.longest_trail(RED);
    assert_eq!(trail.len(), 5);
    for pair in trail.windows(2) {
        let [a, b] = pair else { unreachable!() };
        let shared = state
            .grid()
            .edge_corners(*a)
            .iter()
            .any(|corner| state.grid().edge_corners(*b).contains(corner));
        assert!(shared, "consecutive edges of the trail meet");
    }
    assert!(trail.iter().all(|&edge| state.road(edge) == Some(RED)));
}

#[test]
fn another_players_settlement_breaks_the_road_but_the_players_own_does_not() {
    let mut state = main_phase(RED);
    let tile = centre();
    put_rim(&mut state, RED, tile, 0..5);
    assert_eq!(state.road_length(RED), 5);
    assert_eq!(state.longest_road_holder(), Some(RED));

    let mut own = state.clone();
    own.place_settlement(RED, corner(&own, tile, 2));
    assert_eq!(own.road_length(RED), 5);
    assert_eq!(own.longest_road_holder(), Some(RED));

    // Blue builds on corner 2 from a spur, splitting the road into 2 and 3.
    state.place_road(BLUE, spur(&state, tile, 2));
    state.active = BLUE;
    give(&mut state, BLUE, &SETTLEMENT_COST);
    let events = state
        .apply(&Action::build_settlement(BLUE, corner(&state, tile, 2)))
        .unwrap();
    assert_eq!(state.road_length(RED), 3);
    assert_eq!(
        events.last(),
        Some(&Event::LongestRoadChanged { holder: None })
    );
    assert_eq!(state.longest_road_holder(), None);
}

#[test]
fn a_road_may_end_on_another_players_settlement() {
    let mut state = main_phase(RED);
    let tile = centre();
    put_rim(&mut state, RED, tile, 0..3);
    state.place_settlement(BLUE, corner(&state, tile, 3));
    assert_eq!(state.road_length(RED), 3);
    state.place_settlement(BLUE, corner(&state, tile, 0));
    assert_eq!(state.road_length(RED), 3);
}

#[test]
fn the_first_road_of_five_wins_the_award_and_two_points() {
    let mut state = main_phase(RED);
    let tile = centre();
    put_rim(&mut state, RED, tile, 0..4);
    assert_eq!(state.longest_road_holder(), None);
    assert_eq!(state.victory_points(RED), 0);

    give(&mut state, RED, &ROAD_COST);
    let edge = state.grid().tile_edges(tile)[4];
    let events = state.apply(&Action::build_road(RED, edge)).unwrap();
    assert_eq!(
        events,
        vec![
            Event::RoadPlaced { player: RED, edge },
            Event::LongestRoadChanged { holder: Some(RED) },
        ]
    );
    assert_eq!(state.longest_road_holder(), Some(RED));
    assert_eq!(state.victory_points(RED), LONGEST_ROAD_POINTS);
}

#[test]
fn the_award_passes_only_to_a_strictly_longer_road() {
    let mut state = main_phase(RED);
    put_rim(&mut state, RED, centre(), 0..5);
    assert_eq!(state.longest_road_holder(), Some(RED));

    let east = far_east();
    put_rim(&mut state, BLUE, east, 0..5);
    assert_eq!(state.road_length(BLUE), 5);
    assert_eq!(
        state.longest_road_holder(),
        Some(RED),
        "a tie keeps the holder"
    );

    put_rim(&mut state, BLUE, east, 5..6);
    assert_eq!(state.road_length(BLUE), 6);
    assert_eq!(state.longest_road_holder(), Some(BLUE));
    assert_eq!(state.victory_points(BLUE), LONGEST_ROAD_POINTS);
    assert_eq!(state.victory_points(RED), 0);
}

/// Red holds Longest Road with a road of 6 around the centre; Blue and Green have roads
/// of 5 and `green` far away. Returns the game and the corner that breaks Red's road.
fn red_holds_over(green: usize) -> (GameState, CornerId) {
    let mut state = main_phase(BLUE);
    let tile = centre();
    put_rim(&mut state, RED, tile, 0..5);
    state.place_road(RED, spur(&state, tile, 0));
    put_rim(&mut state, BLUE, far_east(), 0..5);
    put_rim(&mut state, GREEN, far_west(), 0..green);
    assert_eq!(state.road_length(RED), 6);
    assert_eq!(state.longest_road_holder(), Some(RED));
    let breaking = corner(&state, tile, 2);
    (state, breaking)
}

#[test]
fn a_break_hands_the_award_to_the_single_longest_road() {
    let (mut state, breaking) = red_holds_over(4);
    state.place_settlement(GREEN, breaking);
    assert_eq!(state.road_length(RED), 3);
    assert_eq!(state.longest_road_holder(), Some(BLUE));
}

#[test]
fn a_break_that_leaves_a_tie_returns_the_award_to_nobody() {
    let (mut state, breaking) = red_holds_over(5);
    state.place_settlement(GREEN, breaking);
    assert_eq!(state.longest_road_holder(), None);
    assert!((0..3).all(|seat| state.longest_road_points(PlayerId(seat)) == 0));

    // Once returned, a tie at the top still awards nothing; a strictly longer road does.
    put_rim(&mut state, GREEN, far_west(), 5..6);
    assert_eq!(state.longest_road_holder(), Some(GREEN));
}

#[test]
fn a_holder_still_tied_for_longest_after_a_break_keeps_the_award() {
    let (mut state, _) = red_holds_over(4);
    // Blocking the spur's far end costs Red nothing: the road may still end there.
    let tile = centre();
    let far_end = state
        .grid()
        .edge_corners(spur(&state, tile, 0))
        .into_iter()
        .find(|&end| end != corner(&state, tile, 0))
        .unwrap();
    state.place_settlement(BLUE, far_end);
    assert_eq!(state.road_length(RED), 6);
    // Breaking the spur off leaves Red at 5, tied with Blue: Red keeps it.
    state.place_settlement(BLUE, corner(&state, tile, 0));
    assert_eq!(state.road_length(RED), 5);
    assert_eq!(state.longest_road_holder(), Some(RED));
}

#[test]
fn longest_road_points_can_win_the_game() {
    let mut state = main_phase(RED);
    for index in [0, 2, 4] {
        let site = corner(&state, far_east(), index);
        state.place_settlement(RED, site);
        state.buildings.get_mut(&site).unwrap().kind = BuildingKind::City;
    }
    let site = corner(&state, far_west(), 0);
    state.place_settlement(RED, site);
    state.buildings.get_mut(&site).unwrap().kind = BuildingKind::City;
    let tile = centre();
    put_rim(&mut state, RED, tile, 0..4);
    assert_eq!(state.victory_points(RED), 8);

    give(&mut state, RED, &ROAD_COST);
    let edge = state.grid().tile_edges(tile)[4];
    let events = state.apply(&Action::build_road(RED, edge)).unwrap();
    assert_eq!(
        events.last(),
        Some(&Event::GameWon {
            player: RED,
            points: 10
        })
    );
    assert_eq!(state.phase(), Phase::GameOver { winner: RED });
}

#[test]
fn the_holder_round_trips_through_serde() {
    let mut state = main_phase(RED);
    put_rim(&mut state, RED, centre(), 0..5);
    let json = serde_json::to_string(&state).unwrap();
    let back: GameState = serde_json::from_str(&json).unwrap();
    assert_eq!(back.longest_road_holder(), Some(RED));
    assert_eq!(back, state);
}
