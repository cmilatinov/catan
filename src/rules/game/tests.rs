use std::collections::HashSet;

use super::super::board::Terrain;
use super::*;

const THREE: [PlayerColour; 3] = [PlayerColour::Red, PlayerColour::Blue, PlayerColour::Green];
const FOUR: [PlayerColour; 4] = [
    PlayerColour::Red,
    PlayerColour::Blue,
    PlayerColour::Green,
    PlayerColour::Orange,
];
const SEEDS: u64 = 100;

fn game(colours: &[PlayerColour], seed: u64) -> GameState {
    GameState::new(colours, Seed(seed)).expect("a valid new game")
}

/// The corners one edge away from `corner`.
fn neighbours(grid: &HexGrid, corner: CornerId) -> Vec<CornerId> {
    grid.corner_edges(corner)
        .iter()
        .flat_map(|&e| grid.edge_corners(e))
        .filter(|&c| c != corner)
        .collect()
}

/// Plays one setup step for the active player: a random legal settlement, or a random
/// legal road.
fn play_step(state: &mut GameState, picks: &mut Rng) -> Vec<Event> {
    let player = state.active_player();
    let action = match state.phase() {
        Phase::SetupForward(SetupStep::Settlement) | Phase::SetupReverse(SetupStep::Settlement) => {
            let corners = state.legal_corners();
            Action::place_settlement(player, corners[picks.below(corners.len() as u32) as usize])
        }
        _ => {
            let edges = state.legal_edges();
            Action::place_road(player, edges[picks.below(edges.len() as u32) as usize])
        }
    };
    state.apply(&action).expect("a legal action is accepted")
}

/// Plays the whole setup with random legal placements.
fn play_setup(state: &mut GameState, seed: u64) {
    let mut picks = Rng::new(Seed(seed ^ 0x5e70));
    while state.phase() != Phase::Roll {
        play_step(state, &mut picks);
    }
}

fn assert_rejected(state: &mut GameState, action: Action, rejection: Rejection) {
    let before = state.clone();
    assert_eq!(state.apply(&action), Err(rejection));
    assert_eq!(*state, before, "a rejected action changed the state");
}

#[test]
fn a_new_game_has_one_player_per_colour_in_seat_order() {
    let state = game(&FOUR, 7);
    let colours: Vec<_> = state.players().iter().map(|p| p.colour).collect();
    assert_eq!(colours, FOUR);
    assert_eq!(state.seed(), Seed(7));
    assert_eq!(state.active_player(), PlayerId(0));
    assert_eq!(state.phase(), Phase::SetupForward(SetupStep::Settlement));
}

#[test]
fn a_new_game_takes_three_or_four_players_of_distinct_colours() {
    assert_eq!(
        GameState::new(&THREE[..2], Seed(0)),
        Err(NewGameError::PlayerCount(2))
    );
    assert_eq!(
        GameState::new(&PlayerColour::ALL, Seed(0)),
        Err(NewGameError::PlayerCount(5))
    );
    assert_eq!(
        GameState::new(
            &[PlayerColour::Red, PlayerColour::Blue, PlayerColour::Red],
            Seed(0)
        ),
        Err(NewGameError::DuplicateColour(PlayerColour::Red))
    );
}

#[test]
fn the_state_holds_the_generator_the_board_was_drawn_from() {
    for seed in 0..SEEDS {
        let state = game(&THREE, seed);
        let mut rng = Rng::new(Seed(seed));
        let board = Board::generate(&HexGrid::standard(), &mut rng);
        assert_eq!(*state.board(), board);
        assert_eq!(
            *state.rng(),
            rng,
            "the state continues the board's generator"
        );
        assert_eq!(
            state,
            game(&THREE, seed),
            "the same seed gives the same game"
        );
    }
}

#[test]
fn players_start_with_full_pieces_and_an_empty_hand_and_the_bank_is_full() {
    let state = game(&THREE, 1);
    for player in state.players() {
        assert_eq!(player.hand.total(), 0);
        assert_eq!(
            player.pieces,
            Pieces {
                roads: 15,
                settlements: 5,
                cities: 4
            }
        );
    }
    for resource in Resource::ALL {
        assert_eq!(state.bank().get(resource), 19);
    }
}

#[test]
fn setup_runs_forward_then_reverse_then_the_first_player_rolls() {
    for (colours, order) in [
        (&THREE[..], vec![0, 0, 1, 1, 2, 2, 2, 2, 1, 1, 0, 0]),
        (
            &FOUR[..],
            vec![0, 0, 1, 1, 2, 2, 3, 3, 3, 3, 2, 2, 1, 1, 0, 0],
        ),
    ] {
        for seed in 0..SEEDS {
            let mut state = game(colours, seed);
            let mut picks = Rng::new(Seed(seed));
            let mut seen = Vec::new();
            while state.phase() != Phase::Roll {
                seen.push(state.active_player().0);
                play_step(&mut state, &mut picks);
            }
            assert_eq!(seen, order);
            assert_eq!(state.active_player(), PlayerId(0));
            for player in state.players() {
                assert_eq!(player.pieces.settlements, 3);
                assert_eq!(player.pieces.roads, 13);
                assert_eq!(player.pieces.cities, 4);
            }
        }
    }
}

#[test]
fn each_road_ends_a_setup_turn_and_says_who_is_next() {
    let mut state = game(&THREE, 3);
    let corner = state.legal_corners()[0];
    state
        .apply(&Action::place_settlement(PlayerId(0), corner))
        .unwrap();
    let edge = state.legal_edges()[0];
    let events = state.apply(&Action::place_road(PlayerId(0), edge)).unwrap();
    assert_eq!(
        events,
        vec![
            Event::RoadPlaced {
                player: PlayerId(0),
                edge
            },
            Event::TurnStarted {
                player: PlayerId(1),
                phase: Phase::SetupForward(SetupStep::Settlement)
            },
        ]
    );
}

#[test]
fn a_settlement_on_or_next_to_a_building_is_rejected() {
    let mut state = game(&THREE, 4);
    let grid = HexGrid::standard();
    let corner = CornerId(20);
    state
        .apply(&Action::place_settlement(PlayerId(0), corner))
        .unwrap();
    let edge = grid.corner_edges(corner)[0];
    state.apply(&Action::place_road(PlayerId(0), edge)).unwrap();

    assert_rejected(
        &mut state,
        Action::place_settlement(PlayerId(1), corner),
        Rejection::CornerOccupied,
    );
    for neighbour in neighbours(&grid, corner) {
        assert_rejected(
            &mut state,
            Action::place_settlement(PlayerId(1), neighbour),
            Rejection::TooCloseToBuilding { neighbour: corner },
        );
    }
}

#[test]
fn a_road_not_touching_the_settlement_just_placed_is_rejected() {
    let mut state = game(&THREE, 5);
    let grid = HexGrid::standard();
    let corner = CornerId(30);
    state
        .apply(&Action::place_settlement(PlayerId(0), corner))
        .unwrap();
    let away = grid
        .edges()
        .find(|&e| !grid.edge_corners(e).contains(&corner))
        .unwrap();
    assert_rejected(
        &mut state,
        Action::place_road(PlayerId(0), away),
        Rejection::RoadNotAttached { settlement: corner },
    );
}

#[test]
fn a_reverse_road_must_touch_the_second_settlement_not_the_first() {
    let mut state = game(&THREE, 6);
    let mut picks = Rng::new(Seed(6));
    // Forward round, then the last player places a second settlement.
    for _ in 0..7 {
        play_step(&mut state, &mut picks);
    }
    let last = PlayerId(2);
    assert_eq!(state.active_player(), last);
    let Phase::SetupReverse(SetupStep::Road { settlement }) = state.phase() else {
        panic!("expected the reverse road step, got {:?}", state.phase());
    };
    let first = state
        .grid()
        .corners()
        .find(|&c| c != settlement && state.building(c).is_some_and(|b| b.owner == last))
        .unwrap();
    let by_first = state
        .grid()
        .corner_edges(first)
        .iter()
        .copied()
        .find(|&e| state.road(e).is_none())
        .unwrap();
    assert_rejected(
        &mut state,
        Action::place_road(last, by_first),
        Rejection::RoadNotAttached { settlement },
    );
}

#[test]
fn actions_out_of_turn_or_phase_are_rejected() {
    let mut state = game(&THREE, 8);
    assert_rejected(
        &mut state,
        Action::place_settlement(PlayerId(1), CornerId(0)),
        Rejection::NotYourTurn {
            active: PlayerId(0),
        },
    );
    assert_rejected(
        &mut state,
        Action::place_settlement(PlayerId(9), CornerId(0)),
        Rejection::UnknownPlayer,
    );
    assert_rejected(
        &mut state,
        Action::place_road(PlayerId(0), EdgeId(0)),
        Rejection::WrongPhase {
            phase: Phase::SetupForward(SetupStep::Settlement),
        },
    );
    assert_rejected(
        &mut state,
        Action::place_settlement(PlayerId(0), CornerId(200)),
        Rejection::UnknownCorner,
    );
    state
        .apply(&Action::place_settlement(PlayerId(0), CornerId(0)))
        .unwrap();
    assert_rejected(
        &mut state,
        Action::place_settlement(PlayerId(0), CornerId(40)),
        Rejection::WrongPhase {
            phase: Phase::SetupForward(SetupStep::Road {
                settlement: CornerId(0),
            }),
        },
    );
    assert_rejected(
        &mut state,
        Action::place_road(PlayerId(0), EdgeId(200)),
        Rejection::UnknownEdge,
    );

    play_setup(&mut state, 8);
    // A corner the distance rule allows, so the phase alone rejects it.
    let free = state
        .grid()
        .corners()
        .find(|&c| {
            state.building(c).is_none()
                && neighbours(state.grid(), c)
                    .iter()
                    .all(|&n| state.building(n).is_none())
        })
        .unwrap();
    assert_rejected(
        &mut state,
        Action::place_settlement(PlayerId(0), free),
        Rejection::WrongPhase { phase: Phase::Roll },
    );
}

#[test]
fn only_the_second_settlement_grants_one_resource_per_producing_tile() {
    for seed in 0..SEEDS {
        let mut state = game(&FOUR, seed);
        let mut picks = Rng::new(Seed(seed));
        while state.phase() != Phase::Roll {
            let player = state.active_player();
            let before = state.clone();
            let events = play_step(&mut state, &mut picks);
            let Some(&Event::SettlementPlaced { corner, .. }) = events.first() else {
                continue;
            };

            let mut expected = ResourceCounts::default();
            if matches!(before.phase(), Phase::SetupReverse(_)) {
                for &tile in state.grid().corner_tiles(corner) {
                    if let Some(resource) = state.board().tile(tile).terrain.resource() {
                        expected.add(resource, 1);
                    }
                }
            }
            let granted = events
                .iter()
                .filter(|e| matches!(e, Event::ResourceGranted { .. }))
                .count();
            assert_eq!(granted as u32, expected.total());
            assert_eq!(state.player(player).hand, expected, "seed {seed}");
            for resource in Resource::ALL {
                assert_eq!(
                    state.bank().get(resource) + expected.get(resource),
                    before.bank().get(resource)
                );
            }
        }
        let held: u32 = state.players().iter().map(|p| p.hand.total()).sum();
        assert_eq!(held + state.bank().total(), 5 * 19);
    }
}

#[test]
fn the_desert_produces_nothing_for_a_second_settlement() {
    let mut state = game(&THREE, 9);
    let desert = state
        .grid()
        .tiles()
        .find(|&t| state.board().tile(t).terrain == Terrain::Desert)
        .unwrap();
    let corner: CornerId = state.grid().tile_corners(desert)[0];
    let producing = state
        .grid()
        .corner_tiles(corner)
        .iter()
        .filter(|&&t: &&TileId| t != desert)
        .count();

    // Play the forward round away from that corner, then the last player takes it.
    let mut picks = Rng::new(Seed(9));
    while state.phase() != Phase::SetupReverse(SetupStep::Settlement) {
        let player = state.active_player();
        let action = match state.phase() {
            Phase::SetupForward(SetupStep::Settlement) => {
                let blocked = neighbours(state.grid(), corner);
                let c = state
                    .legal_corners()
                    .into_iter()
                    .find(|c| *c != corner && !blocked.contains(c))
                    .unwrap();
                Action::place_settlement(player, c)
            }
            _ => {
                let edges = state.legal_edges();
                Action::place_road(player, edges[picks.below(edges.len() as u32) as usize])
            }
        };
        state.apply(&action).unwrap();
    }
    let player = state.active_player();
    let events = state
        .apply(&Action::place_settlement(player, corner))
        .unwrap();
    let tiles: Vec<TileId> = events
        .iter()
        .filter_map(|e| match e {
            Event::ResourceGranted { tile, .. } => Some(*tile),
            _ => None,
        })
        .collect();
    assert_eq!(tiles.len(), producing);
    assert!(!tiles.contains(&desert));
    assert_eq!(state.player(player).hand.total() as usize, producing);
}

#[test]
fn legal_corners_and_edges_follow_the_setup_step() {
    let mut state = game(&THREE, 10);
    let grid = HexGrid::standard();
    assert_eq!(state.legal_corners().len(), grid.corner_count());
    assert!(state.legal_edges().is_empty());

    let corner = CornerId(25);
    state
        .apply(&Action::place_settlement(PlayerId(0), corner))
        .unwrap();
    assert!(state.legal_corners().is_empty());
    assert_eq!(state.legal_edges(), grid.corner_edges(corner).to_vec());

    let edge = grid.corner_edges(corner)[0];
    state.apply(&Action::place_road(PlayerId(0), edge)).unwrap();
    let legal: HashSet<CornerId> = state.legal_corners().into_iter().collect();
    let mut blocked = neighbours(&grid, corner);
    blocked.push(corner);
    for c in grid.corners() {
        assert_eq!(legal.contains(&c), !blocked.contains(&c), "corner {c:?}");
    }

    play_setup(&mut state, 10);
    assert!(state.legal_corners().is_empty());
    assert!(state.legal_edges().is_empty());
}

#[test]
fn the_queries_list_exactly_the_placements_apply_accepts() {
    for seed in 0..20 {
        let mut state = game(&THREE, seed);
        let mut picks = Rng::new(Seed(seed));
        while state.phase() != Phase::Roll {
            let player = state.active_player();
            let corners: HashSet<_> = state.legal_corners().into_iter().collect();
            for corner in state.grid().corners() {
                let ok = state
                    .clone()
                    .apply(&Action::place_settlement(player, corner))
                    .is_ok();
                assert_eq!(ok, corners.contains(&corner));
            }
            let edges: HashSet<_> = state.legal_edges().into_iter().collect();
            for edge in state.grid().edges() {
                let ok = state
                    .clone()
                    .apply(&Action::place_road(player, edge))
                    .is_ok();
                assert_eq!(ok, edges.contains(&edge));
            }
            play_step(&mut state, &mut picks);
        }
    }
}

#[test]
fn state_and_actions_round_trip_through_serde() {
    let mut state = game(&FOUR, 11);
    let mut picks = Rng::new(Seed(11));
    let mut actions = Vec::new();
    while state.phase() != Phase::Roll {
        let before = state.clone();
        play_step(&mut state, &mut picks);
        // Recover the action from what changed, to replay it later.
        let player = before.active_player();
        let corner = state
            .grid()
            .corners()
            .find(|&c| before.building(c).is_none() && state.building(c).is_some());
        let edge = state
            .grid()
            .edges()
            .find(|&e| before.road(e).is_none() && state.road(e).is_some());
        actions.push(match (corner, edge) {
            (Some(c), _) => Action::place_settlement(player, c),
            (_, Some(e)) => Action::place_road(player, e),
            _ => unreachable!(),
        });

        let json = serde_json::to_string(&state).unwrap();
        let back: GameState = serde_json::from_str(&json).unwrap();
        assert_eq!(back, state);
    }

    let json = serde_json::to_string(&actions).unwrap();
    let back: Vec<Action> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, actions);

    // A seed and the action list replay the same game.
    let mut replay = game(&FOUR, 11);
    for action in &back {
        replay.apply(action).unwrap();
    }
    assert_eq!(replay, state);

    let rejection = Rejection::TooCloseToBuilding {
        neighbour: CornerId(3),
    };
    let json = serde_json::to_string(&rejection).unwrap();
    assert_eq!(serde_json::from_str::<Rejection>(&json).unwrap(), rejection);
}
