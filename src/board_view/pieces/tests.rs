use super::*;
use crate::board_view::test_games::{after_setup, play_until};
use crate::rules::{BuildingKind, PlayerColour, Seed};

fn new_game() -> GameState {
    let colours = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
    GameState::new(&colours, Seed(7)).expect("three distinct colours")
}

#[test]
fn setup_places_the_piece_the_rules_ask_for_whatever_was_picked() {
    let mut state = new_game();
    let placement = Placement::current(&state, Some(Placement::City));
    assert_eq!(placement, Some(Placement::Settlement));

    let spot = Placement::Settlement.legal_spots(&state)[0];
    let action = Placement::Settlement.action(&state, spot).unwrap();
    state.apply(&action).expect("a legal setup settlement");
    assert_eq!(
        Placement::current(&state, None),
        Some(Placement::Road),
        "a road follows the settlement"
    );
}

#[test]
fn legal_spots_are_the_rules_legal_corners_and_edges() {
    let state = after_setup(7);
    let main = play_until(state, |state| state.phase() == Phase::Main).unwrap();
    let edges: Vec<_> = main.legal_edges().into_iter().map(Spot::Edge).collect();
    let corners: Vec<_> = main.legal_corners().into_iter().map(Spot::Corner).collect();
    let cities: Vec<_> = main
        .legal_city_corners()
        .into_iter()
        .map(Spot::Corner)
        .collect();
    assert_eq!(Placement::Road.legal_spots(&main), edges);
    assert_eq!(Placement::Settlement.legal_spots(&main), corners);
    assert_eq!(Placement::City.legal_spots(&main), cities);
    assert_eq!(Placement::Road.can_build(&main), !edges.is_empty());
}

#[test]
fn nothing_is_placed_or_built_before_the_roll() {
    let state = after_setup(7);
    assert_eq!(state.phase(), Phase::Roll);
    assert_eq!(Placement::current(&state, Some(Placement::Road)), None);
    for placement in [Placement::Road, Placement::Settlement, Placement::City] {
        assert!(
            !placement.can_build(&state),
            "{placement:?} before the roll"
        );
    }
}

#[test]
fn picking_finds_the_spot_under_the_point_and_nothing_far_from_one() {
    let state = new_game();
    let grid = state.grid();
    let edge = grid.edges().nth(10).unwrap();
    let corner = grid.corners().nth(10).unwrap();
    let on_edge = grid.edge_position(edge, TILE_RADIUS);
    let on_corner = grid.corner_position(corner, TILE_RADIUS);
    assert_eq!(Placement::Road.pick(grid, on_edge), Some(Spot::Edge(edge)));
    assert_eq!(
        Placement::City.pick(grid, on_corner),
        Some(Spot::Corner(corner))
    );
    let tile_centre = grid.tile_position(grid.tiles().next().unwrap(), TILE_RADIUS);
    assert_eq!(Placement::Settlement.pick(grid, tile_centre), None);
}

#[test]
fn a_city_build_upgrades_the_settlement() {
    let mut state = (0..20)
        .find_map(|seed| {
            play_until(after_setup(seed), |state| {
                state.phase() == Phase::Main && Placement::City.can_build(state)
            })
        })
        .expect("some player affords a city in one of the games");
    let spot = Placement::City.legal_spots(&state)[0];
    let Spot::Corner(corner) = spot else {
        panic!("a city goes on a corner");
    };
    let action = Placement::City.action(&state, spot).unwrap();
    let events = state.apply(&action).expect("a legal city");
    assert_eq!(state.building(corner).unwrap().kind, BuildingKind::City);
    assert!(events.contains(&Event::CityPlaced {
        player: action.player,
        corner,
    }));
}

#[test]
fn a_build_needs_a_spot_of_the_right_kind() {
    let state = after_setup(7);
    let edge = state.grid().edges().next().unwrap();
    assert_eq!(Placement::City.action(&state, Spot::Edge(edge)), None);
}
