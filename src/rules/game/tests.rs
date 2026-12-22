use std::collections::HashSet;

use super::super::board::{Terrain, Tile};
use super::super::hex::Axial;
use super::*;

const THREE: [PlayerColor; 3] = [PlayerColor::Red, PlayerColor::Blue, PlayerColor::Green];
const FOUR: [PlayerColor; 4] = [
    PlayerColor::Red,
    PlayerColor::Blue,
    PlayerColor::Green,
    PlayerColor::Orange,
];
const SEEDS: u64 = 100;

fn game(colors: &[PlayerColor], seed: u64) -> GameState {
    GameState::new(colors, Seed(seed)).expect("a valid new game")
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
    let action = if state.phase().setup_step() == Some(SetupStep::Settlement) {
        Action::place_settlement(player, pick(&state.legal_corners(), picks))
    } else {
        Action::place_road(player, pick(&state.legal_edges(), picks))
    };
    state.apply(&action).expect("a legal action is accepted")
}

/// A random item of `items`.
fn pick<T: Copy>(items: &[T], picks: &mut Rng) -> T {
    let count = u32::try_from(items.len()).unwrap();
    items[picks.below(count) as usize]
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
fn a_new_game_has_one_player_per_color_in_seat_order() {
    let state = game(&FOUR, 7);
    let colors: Vec<_> = state.players().iter().map(|p| p.color).collect();
    assert_eq!(colors, FOUR);
    assert_eq!(state.seed(), Seed(7));
    assert_eq!(state.active_player(), PlayerId(0));
    assert_eq!(state.phase(), Phase::SetupForward(SetupStep::Settlement));
}

#[test]
fn a_new_game_takes_two_to_four_players_of_distinct_colors() {
    assert_eq!(
        GameState::new(&THREE[..1], Seed(0)),
        Err(NewGameError::PlayerCount(1))
    );
    assert_eq!(
        GameState::new(&PlayerColor::ALL, Seed(0)),
        Err(NewGameError::PlayerCount(5))
    );
    assert_eq!(
        GameState::new(
            &[PlayerColor::Red, PlayerColor::Blue, PlayerColor::Red],
            Seed(0)
        ),
        Err(NewGameError::DuplicateColor(PlayerColor::Red))
    );
}

#[test]
fn the_state_holds_the_generator_the_board_and_deck_were_drawn_from() {
    for seed in 0..SEEDS {
        let state = game(&THREE, seed);
        let mut rng = Rng::new(Seed(seed));
        let board = Board::generate(&HexGrid::standard(), &mut rng);
        assert_eq!(*state.board(), board);
        assert_eq!(
            state.development_deck,
            Some(development::shuffled_deck(&mut rng))
        );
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
    for (colors, order) in [
        (&THREE[..], vec![0, 0, 1, 1, 2, 2, 2, 2, 1, 1, 0, 0]),
        (
            &FOUR[..],
            vec![0, 0, 1, 1, 2, 2, 3, 3, 3, 3, 2, 2, 1, 1, 0, 0],
        ),
    ] {
        for seed in 0..SEEDS {
            let mut state = game(colors, seed);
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
        let action = if state.phase().setup_step() == Some(SetupStep::Settlement) {
            let blocked = neighbours(state.grid(), corner);
            let away = state
                .legal_corners()
                .into_iter()
                .find(|c| *c != corner && !blocked.contains(c))
                .unwrap();
            Action::place_settlement(player, away)
        } else {
            Action::place_road(player, pick(&state.legal_edges(), &mut picks))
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

// Rolling, production, building, ending a turn and victory.
//
// The builder below writes the state's private fields directly, so a test reaches the
// main phase with exactly the pieces, hands and board it needs, without replaying setup.

/// A game in the main phase of player 0's turn with nothing on the board yet.
fn main_phase(seed: u64) -> GameState {
    let mut state = game(&THREE, seed);
    state.phase = Phase::Main;
    state
}

/// A game right after a random legal setup: player 0 to roll.
fn after_setup(seed: u64) -> GameState {
    after_setup_of(&THREE, seed)
}

/// A game of `colors` right after a random legal setup.
fn after_setup_of(colors: &[PlayerColor], seed: u64) -> GameState {
    let mut state = game(colors, seed);
    play_setup(&mut state, seed);
    state
}

fn put_settlement(state: &mut GameState, player: PlayerId, corner: CornerId) {
    state.place_settlement(player, corner);
}

fn put_city(state: &mut GameState, player: PlayerId, corner: CornerId) {
    state.place_settlement(player, corner);
    state.buildings.get_mut(&corner).unwrap().kind = BuildingKind::City;
    let pieces = &mut state.players[player.index()].pieces;
    pieces.cities -= 1;
    pieces.settlements += 1;
}

fn put_road(state: &mut GameState, player: PlayerId, edge: EdgeId) {
    state.place_road(player, edge);
}

/// Moves `cards` from the bank to the player's hand.
fn give(state: &mut GameState, player: PlayerId, cards: &ResourceCounts) {
    state.bank.remove_counts(cards);
    state.players[player.index()].hand.add_counts(cards);
}

/// The middle tile of the board.
fn centre(state: &GameState) -> TileId {
    state.grid().tile_at(Axial::new(0, 0)).unwrap()
}

/// Makes `tile` the only numbered tile, a `terrain` tile showing `number`, and puts the
/// robber on another tile.
fn only_numbered_tile(state: &mut GameState, tile: TileId, terrain: Terrain, number: u32) {
    for other in state.board.tiles.iter_mut() {
        other.token = None;
    }
    state.board.tiles[tile.index()] = Tile {
        terrain,
        token: Some(number),
    };
    state.board.robber = state.grid.tiles().find(|&t| t != tile).unwrap();
}

/// Two dice adding up to `total`, from 2 to 12.
fn dice_totalling(total: u32) -> Dice {
    let first = (total - LOWEST_FACE).min(HIGHEST_FACE);
    Dice {
        first,
        second: total - first,
    }
}

/// Dice drawn from the state's throw seed, standing in for a throw in random games.
fn thrown_dice(state: &GameState) -> Dice {
    let mut rng = Rng::new(Seed(state.throw_seed().value));
    Dice {
        first: rng.below(HIGHEST_FACE) + LOWEST_FACE,
        second: rng.below(HIGHEST_FACE) + LOWEST_FACE,
    }
}

fn granted(events: &[Event]) -> Vec<(PlayerId, Resource, u32)> {
    events
        .iter()
        .filter_map(|event| match *event {
            Event::ResourceGranted {
                player,
                resource,
                count,
                ..
            } => Some((player, resource, count)),
            _ => None,
        })
        .collect()
}

#[test]
fn every_roll_of_two_faces_is_taken_and_its_total_decides_the_phase() {
    let start = after_setup(4);
    for first in LOWEST_FACE..=HIGHEST_FACE {
        for second in LOWEST_FACE..=HIGHEST_FACE {
            let mut state = start.clone();
            let dice = Dice { first, second };
            let events = state.apply(&Action::roll(PlayerId(0), dice)).unwrap();
            assert_eq!(
                events[0],
                Event::DiceRolled {
                    player: PlayerId(0),
                    dice
                }
            );
            assert_eq!(state.last_roll(), Some(dice));
            assert_eq!(state.roll_counts().of(dice.total()), 1);
            assert_eq!(state.roll_counts().rolls(), 1);
            let expected = if dice.total() == 7 {
                Phase::Robber(RobberStep::Move)
            } else {
                Phase::Main
            };
            assert_eq!(state.phase(), expected, "{dice:?}");
        }
    }
}

#[test]
fn dice_outside_one_to_six_are_rejected() {
    let mut state = after_setup(4);
    for dice in [
        Dice {
            first: 0,
            second: 3,
        },
        Dice {
            first: 3,
            second: 0,
        },
        Dice {
            first: 7,
            second: 1,
        },
        Dice {
            first: 2,
            second: 7,
        },
        Dice {
            first: u32::MAX,
            second: u32::MAX,
        },
    ] {
        assert_rejected(
            &mut state,
            Action::roll(PlayerId(0), dice),
            Rejection::InvalidDice { dice },
        );
    }
}

#[test]
fn rolling_outside_the_roll_phase_is_rejected_before_the_dice_are_read() {
    let mut state = main_phase(4);
    let dice = Dice {
        first: 9,
        second: 1,
    };
    assert_rejected(
        &mut state,
        Action::roll(PlayerId(0), dice),
        Rejection::WrongPhase { phase: Phase::Main },
    );
}

#[test]
fn the_throw_seed_holds_until_a_roll_draws_it() {
    for seed in 0..SEEDS {
        let mut state = after_setup(seed);
        let throw = state.throw_seed();
        assert_eq!(state.throw_seed(), throw, "reading it draws nothing");
        assert_eq!(after_setup(seed).throw_seed(), throw, "the seed decides it");

        let mut rng = state.rng().clone();
        assert_eq!(rng.throw_seed(), throw);
        state
            .apply(&Action::roll(PlayerId(0), dice_totalling(8)))
            .unwrap();
        assert_eq!(*state.rng(), rng, "the roll drew exactly the throw seed");
        assert_ne!(state.throw_seed(), throw, "the next throw starts anew");
    }
}

#[test]
fn a_rejected_roll_leaves_the_throw_seed() {
    let mut state = after_setup(9);
    let throw = state.throw_seed();
    let dice = Dice {
        first: 0,
        second: 0,
    };
    assert!(state.apply(&Action::roll(PlayerId(0), dice)).is_err());
    assert_eq!(state.throw_seed(), throw);
}

#[test]
fn local_players_are_named_after_their_seats() {
    let state = game(&FOUR, 7);
    let names: Vec<&str> = state.players().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Player 1", "Player 2", "Player 3", "Player 4"]);
}

#[test]
fn seats_give_the_players_their_names_and_colors() {
    let seats = [
        Seat {
            color: PlayerColor::Purple,
            name: "Ada".to_owned(),
        },
        Seat {
            color: PlayerColor::Red,
            name: "Brook".to_owned(),
        },
        Seat {
            color: PlayerColor::Green,
            name: "Cy".to_owned(),
        },
    ];
    let state = GameState::with_seats(&seats, Seed(3)).unwrap();
    for (player, seat) in state.players().iter().zip(&seats) {
        assert_eq!(player.name, seat.name);
        assert_eq!(player.color, seat.color);
    }
    let json = serde_json::to_string(&state).unwrap();
    assert_eq!(serde_json::from_str::<GameState>(&json).unwrap(), state);

    let same = GameState::new(
        &[PlayerColor::Purple, PlayerColor::Red, PlayerColor::Green],
        Seed(3),
    )
    .unwrap();
    assert_eq!(same.board(), state.board(), "names do not change the board");
}

#[test]
fn seats_follow_the_color_rules() {
    let seats = [
        Seat::numbered(PlayerId(0), PlayerColor::Red),
        Seat::numbered(PlayerId(1), PlayerColor::Red),
        Seat::numbered(PlayerId(2), PlayerColor::Blue),
    ];
    assert_eq!(
        GameState::with_seats(&seats, Seed(1)),
        Err(NewGameError::DuplicateColor(PlayerColor::Red))
    );
    assert_eq!(
        GameState::with_seats(&seats[..1], Seed(1)),
        Err(NewGameError::PlayerCount(1))
    );
}

#[test]
fn a_seven_moves_to_the_robber_phase_without_producing() {
    let mut state = after_setup(12);
    let before = state.clone();
    let events = state
        .apply(&Action::roll(PlayerId(0), dice_totalling(7)))
        .unwrap();
    assert_eq!(events.len(), 1, "only the roll: {events:?}");
    assert_eq!(state.phase(), Phase::Robber(RobberStep::Move));
    assert_eq!(state.players(), before.players());
    assert_rejected(
        &mut state,
        Action::end_turn(PlayerId(0)),
        Rejection::WrongPhase {
            phase: Phase::Robber(RobberStep::Move),
        },
    );
}

#[test]
fn a_roll_pays_one_per_settlement_and_two_per_city() {
    let mut state = main_phase(13);
    let tile = centre(&state);
    let corners = state.grid().tile_corners(tile);
    put_settlement(&mut state, PlayerId(1), corners[0]);
    put_city(&mut state, PlayerId(2), corners[2]);
    put_settlement(&mut state, PlayerId(0), corners[4]);
    only_numbered_tile(&mut state, tile, Terrain::Stone, 5);

    state.phase = Phase::Roll;
    let events = state
        .apply(&Action::roll(PlayerId(0), dice_totalling(5)))
        .unwrap();
    assert_eq!(
        granted(&events),
        vec![
            (PlayerId(1), Resource::Stone, 1),
            (PlayerId(2), Resource::Stone, 2),
            (PlayerId(0), Resource::Stone, 1),
        ]
    );
    for (seat, stone) in [1, 1, 2].into_iter().enumerate() {
        let hand = state.player(PlayerId::from_index(seat)).hand;
        assert_eq!(
            hand,
            ResourceCounts {
                stone,
                ..ResourceCounts::default()
            }
        );
    }
    assert_eq!(state.bank().stone, 19 - 4);
    assert_eq!(state.phase(), Phase::Main);
}

#[test]
fn a_tile_without_the_rolled_number_or_under_the_robber_produces_nothing() {
    let mut state = main_phase(14);
    let tile = centre(&state);
    let corner = state.grid().tile_corners(tile)[0];
    put_city(&mut state, PlayerId(0), corner);
    only_numbered_tile(&mut state, tile, Terrain::Wheat, 9);

    state.phase = Phase::Roll;
    let events = state
        .apply(&Action::roll(PlayerId(0), dice_totalling(8)))
        .unwrap();
    assert!(granted(&events).is_empty());

    state.phase = Phase::Roll;
    state.board.robber = tile;
    let events = state
        .apply(&Action::roll(PlayerId(0), dice_totalling(9)))
        .unwrap();
    assert!(granted(&events).is_empty());
    assert_eq!(state.player(PlayerId(0)).hand.total(), 0);
}

#[test]
fn when_the_bank_cannot_pay_two_players_owed_a_resource_nobody_gets_it() {
    let mut state = main_phase(15);
    let tile = centre(&state);
    let corners = state.grid().tile_corners(tile);
    put_settlement(&mut state, PlayerId(0), corners[0]);
    put_city(&mut state, PlayerId(1), corners[3]);
    only_numbered_tile(&mut state, tile, Terrain::Brick, 6);

    // Three brick are owed; the bank holds two.
    state.bank.brick = 2;
    state.phase = Phase::Roll;
    let events = state
        .apply(&Action::roll(PlayerId(0), dice_totalling(6)))
        .unwrap();
    assert!(granted(&events).is_empty());
    assert!(events.contains(&Event::BankShortage {
        resource: Resource::Brick,
        owed: 3
    }));
    assert_eq!(state.bank().brick, 2);

    // With exactly three, everyone is paid.
    state.bank.brick = 3;
    state.phase = Phase::Roll;
    let events = state
        .apply(&Action::roll(PlayerId(0), dice_totalling(6)))
        .unwrap();
    assert_eq!(granted(&events).len(), 2);
    assert_eq!(state.bank().brick, 0);
    assert_eq!(state.player(PlayerId(0)).hand.brick, 1);
    assert_eq!(state.player(PlayerId(1)).hand.brick, 2);
}

#[test]
fn when_the_bank_cannot_pay_a_lone_owed_player_it_pays_what_it_has_left() {
    let mut state = main_phase(27);
    let tile = centre(&state);
    let corners = state.grid().tile_corners(tile);
    put_settlement(&mut state, PlayerId(0), corners[0]);
    put_city(&mut state, PlayerId(0), corners[3]);
    only_numbered_tile(&mut state, tile, Terrain::Forest, 4);

    // Player 0 alone is owed three wood; the bank holds two and pays both.
    state.bank.wood = 2;
    state.phase = Phase::Roll;
    let events = state
        .apply(&Action::roll(PlayerId(0), dice_totalling(4)))
        .unwrap();
    assert!(events.contains(&Event::BankShortage {
        resource: Resource::Wood,
        owed: 3
    }));
    assert_eq!(
        granted(&events),
        vec![
            (PlayerId(0), Resource::Wood, 1),
            (PlayerId(0), Resource::Wood, 1),
        ]
    );
    assert_eq!(state.bank().wood, 0);
    assert_eq!(state.player(PlayerId(0)).hand.wood, 2);

    // With the bank empty, the lone player gets nothing and no grant is announced.
    state.phase = Phase::Roll;
    let events = state
        .apply(&Action::roll(PlayerId(0), dice_totalling(4)))
        .unwrap();
    assert!(granted(&events).is_empty());
    assert_eq!(state.player(PlayerId(0)).hand.wood, 2);
}

#[test]
fn a_road_costs_brick_and_wood_and_connects_to_the_players_network() {
    let mut state = main_phase(16);
    let tile = centre(&state);
    let corners = state.grid().tile_corners(tile);
    let edges = state.grid().tile_edges(tile);
    let player = PlayerId(0);
    put_settlement(&mut state, player, corners[0]);
    give(&mut state, player, &ResourceCounts::uniform(3));

    // Edge 0 touches the settlement; edge 1 touches only the new road; edge 3 nothing.
    assert_rejected(
        &mut state,
        Action::build_road(player, edges[3]),
        Rejection::RoadNotConnected,
    );
    let events = state.apply(&Action::build_road(player, edges[0])).unwrap();
    assert_eq!(
        events,
        vec![Event::RoadPlaced {
            player,
            edge: edges[0]
        }]
    );
    state.apply(&Action::build_road(player, edges[1])).unwrap();
    let hand = state.player(player).hand;
    assert_eq!((hand.brick, hand.wood, hand.sheep), (1, 1, 3));
    assert_eq!(state.bank().brick, 19 - 3 + 2);
    assert_eq!(state.player(player).pieces.roads, 13);
    assert_rejected(
        &mut state,
        Action::build_road(player, edges[1]),
        Rejection::EdgeOccupied,
    );

    state.players[0].hand.brick = 0;
    assert_rejected(
        &mut state,
        Action::build_road(player, edges[2]),
        Rejection::CannotAfford { cost: ROAD_COST },
    );
    state.players[0].hand.brick = 1;
    state.players[0].pieces.roads = 0;
    assert_rejected(
        &mut state,
        Action::build_road(player, edges[2]),
        Rejection::NoRoadsLeft,
    );
}

#[test]
fn a_road_may_not_pass_through_another_players_building() {
    let mut state = main_phase(17);
    let tile = centre(&state);
    let corners = state.grid().tile_corners(tile);
    let edges = state.grid().tile_edges(tile);
    // Player 0's road on edge 0 ends at corner 1, where player 1 has a settlement.
    put_road(&mut state, PlayerId(0), edges[0]);
    put_settlement(&mut state, PlayerId(1), corners[1]);
    give(&mut state, PlayerId(0), &ResourceCounts::uniform(2));

    assert_rejected(
        &mut state,
        Action::build_road(PlayerId(0), edges[1]),
        Rejection::RoadNotConnected,
    );
    // The road's other end, corner 0, is free, so the road extends from there.
    state
        .apply(&Action::build_road(PlayerId(0), edges[5]))
        .unwrap();
}

#[test]
fn a_settlement_costs_four_cards_and_stands_on_the_players_road_by_the_distance_rule() {
    let mut state = main_phase(18);
    let tile = centre(&state);
    let corners = state.grid().tile_corners(tile);
    let edges = state.grid().tile_edges(tile);
    let player = PlayerId(0);
    put_settlement(&mut state, player, corners[0]);
    put_road(&mut state, player, edges[0]);
    put_road(&mut state, player, edges[1]);
    give(&mut state, player, &ResourceCounts::uniform(2));

    assert_rejected(
        &mut state,
        Action::build_settlement(player, corners[1]),
        Rejection::TooCloseToBuilding {
            neighbour: corners[0],
        },
    );
    assert_rejected(
        &mut state,
        Action::build_settlement(player, corners[4]),
        Rejection::SettlementNotConnected,
    );
    assert_rejected(
        &mut state,
        Action::build_settlement(player, corners[0]),
        Rejection::CornerOccupied,
    );
    let events = state
        .apply(&Action::build_settlement(player, corners[2]))
        .unwrap();
    assert_eq!(
        events,
        vec![Event::SettlementPlaced {
            player,
            corner: corners[2]
        }]
    );
    let hand = state.player(player).hand;
    assert_eq!(
        hand,
        ResourceCounts {
            stone: 2,
            ..ResourceCounts::uniform(1)
        }
    );
    assert_eq!(state.player(player).pieces.settlements, 3);

    // Another road out, then a card short, then no pieces.
    put_road(&mut state, player, edges[2]);
    put_road(&mut state, player, edges[3]);
    state.players[0].hand.brick = 0;
    assert_rejected(
        &mut state,
        Action::build_settlement(player, corners[4]),
        Rejection::CannotAfford {
            cost: SETTLEMENT_COST,
        },
    );
    give(&mut state, player, &SETTLEMENT_COST);
    state.players[0].pieces.settlements = 0;
    assert_rejected(
        &mut state,
        Action::build_settlement(player, corners[4]),
        Rejection::NoSettlementsLeft,
    );
}

#[test]
fn a_city_upgrades_the_players_own_settlement_and_returns_the_settlement_piece() {
    let mut state = main_phase(19);
    let corners = state.grid().tile_corners(centre(&state));
    let player = PlayerId(0);
    put_settlement(&mut state, player, corners[0]);
    put_settlement(&mut state, PlayerId(1), corners[2]);
    put_city(&mut state, player, corners[4]);
    give(&mut state, player, &CITY_COST);

    for corner in [corners[2], corners[4], corners[1]] {
        assert_rejected(
            &mut state,
            Action::build_city(player, corner),
            Rejection::NotYourSettlement,
        );
    }
    assert_rejected(
        &mut state,
        Action::build_city(player, CornerId(200)),
        Rejection::UnknownCorner,
    );
    assert_eq!(state.legal_city_corners(), vec![corners[0]]);
    let events = state
        .apply(&Action::build_city(player, corners[0]))
        .unwrap();
    assert_eq!(
        events,
        vec![Event::CityPlaced {
            player,
            corner: corners[0]
        }]
    );
    assert_eq!(state.building(corners[0]).unwrap().kind, BuildingKind::City);
    assert_eq!(state.player(player).hand.total(), 0);
    assert_eq!(*state.bank(), ResourceCounts::uniform(19));
    assert_eq!(
        state.player(player).pieces,
        Pieces {
            roads: 15,
            settlements: 5,
            cities: 2
        }
    );
}

#[test]
fn a_city_needs_two_wheat_three_stone_and_a_city_piece() {
    let mut state = main_phase(20);
    let corner = state.grid().tile_corners(centre(&state))[0];
    let player = PlayerId(0);
    put_settlement(&mut state, player, corner);
    give(
        &mut state,
        player,
        &ResourceCounts {
            wheat: 2,
            stone: 2,
            ..ResourceCounts::default()
        },
    );
    assert_rejected(
        &mut state,
        Action::build_city(player, corner),
        Rejection::CannotAfford { cost: CITY_COST },
    );
    give(&mut state, player, &CITY_COST);
    state.players[0].pieces.cities = 0;
    assert_rejected(
        &mut state,
        Action::build_city(player, corner),
        Rejection::NoCitiesLeft,
    );
    assert!(state.legal_city_corners().is_empty());
}

#[test]
fn building_is_only_allowed_in_the_main_phase_after_rolling() {
    let mut state = after_setup(21);
    let player = PlayerId(0);
    give(&mut state, player, &ResourceCounts::uniform(5));
    // A road and a city the main phase would accept, so the phase alone rejects them.
    let mut main = state.clone();
    main.phase = Phase::Main;
    let edge = main.legal_edges()[0];
    let corner = main.legal_city_corners()[0];
    for action in [
        Action::build_road(player, edge),
        Action::build_settlement(player, CornerId(0)),
        Action::build_city(player, corner),
        Action::end_turn(player),
    ] {
        assert_rejected(
            &mut state,
            action,
            Rejection::WrongPhase { phase: Phase::Roll },
        );
    }
    assert!(state.legal_edges().is_empty());
    assert!(state.legal_city_corners().is_empty());

    state
        .apply(&Action::roll(player, dice_totalling(6)))
        .unwrap();
    assert_rejected(
        &mut state,
        Action::roll(player, dice_totalling(8)),
        Rejection::WrongPhase { phase: Phase::Main },
    );
    let legal = state.legal_edges();
    assert!(!legal.is_empty(), "the player's setup roads lead somewhere");
    state.apply(&Action::build_road(player, legal[0])).unwrap();
    assert_eq!(state.legal_city_corners().len(), 2);
}

#[test]
fn ending_a_turn_passes_to_the_next_players_roll() {
    let mut state = after_setup(22);
    for expected in [1, 2, 0, 1] {
        let player = state.active_player();
        state
            .apply(&Action::roll(player, dice_totalling(8)))
            .unwrap();
        assert_rejected(
            &mut state,
            Action::end_turn(PlayerId::from_index(expected)),
            Rejection::NotYourTurn { active: player },
        );
        let events = state.apply(&Action::end_turn(player)).unwrap();
        let next = PlayerId::from_index(expected);
        assert_eq!(
            events,
            vec![Event::TurnStarted {
                player: next,
                phase: Phase::Roll
            }]
        );
        assert_eq!(state.active_player(), next);
        assert_eq!(state.phase(), Phase::Roll);
    }
}

#[test]
fn victory_points_count_one_per_settlement_and_two_per_city() {
    let mut state = main_phase(23);
    let corners = state.grid().tile_corners(centre(&state));
    put_settlement(&mut state, PlayerId(0), corners[0]);
    put_city(&mut state, PlayerId(0), corners[2]);
    put_city(&mut state, PlayerId(1), corners[4]);
    assert_eq!(state.victory_points(PlayerId(0)), 3);
    assert_eq!(state.victory_points(PlayerId(1)), 2);
    assert_eq!(state.victory_points(PlayerId(2)), 0);
}

/// The first corner where a settlement could stand, ignoring roads.
fn free_site(state: &GameState) -> CornerId {
    state
        .grid()
        .corners()
        .find(|&corner| state.check_settlement_site(corner).is_ok())
        .unwrap()
}

/// Player 0 with three cities and three settlements, 9 points, in the main phase. Returns
/// the cities, the settlements and a free site beside none of them.
fn nine_points(seed: u64) -> (GameState, Vec<CornerId>, Vec<CornerId>, CornerId) {
    let mut state = main_phase(seed);
    let mut cities = Vec::new();
    let mut settlements = Vec::new();
    for _ in 0..3 {
        let corner = free_site(&state);
        put_city(&mut state, PlayerId(0), corner);
        cities.push(corner);
    }
    for _ in 0..3 {
        let corner = free_site(&state);
        put_settlement(&mut state, PlayerId(0), corner);
        settlements.push(corner);
    }
    let site = free_site(&state);
    (state, cities, settlements, site)
}

#[test]
fn reaching_ten_points_ends_the_game_and_later_actions_are_rejected() {
    let (mut state, _, settlements, site) = nine_points(24);
    let player = PlayerId(0);
    assert_eq!(state.victory_points(player), 9);

    // A road beside the free site, then the settlement there makes 10.
    let road = state.grid().corner_edges(site)[0];
    put_road(&mut state, player, road);
    give(&mut state, player, &SETTLEMENT_COST);
    give(&mut state, player, &CITY_COST);
    let events = state
        .apply(&Action::build_settlement(player, site))
        .unwrap();
    assert_eq!(events.last(), Some(&Event::GameWon { player, points: 10 }));
    assert_eq!(state.phase(), Phase::GameOver { winner: player });

    for action in [
        Action::end_turn(player),
        Action::roll(PlayerId(1), dice_totalling(8)),
        Action::build_city(player, settlements[0]),
    ] {
        assert_rejected(&mut state, action, Rejection::GameOver { winner: player });
    }
    assert!(state.legal_corners().is_empty());
    assert!(state.legal_edges().is_empty());
    assert!(state.legal_city_corners().is_empty());
}

#[test]
fn a_city_that_reaches_ten_points_also_wins() {
    let (mut state, _, settlements, _) = nine_points(25);
    let player = PlayerId(0);
    give(&mut state, player, &CITY_COST);
    let events = state
        .apply(&Action::build_city(player, settlements[0]))
        .unwrap();
    assert_eq!(events.last(), Some(&Event::GameWon { player, points: 10 }));
    assert_eq!(state.phase(), Phase::GameOver { winner: player });
}

#[test]
fn nine_points_do_not_end_the_game() {
    let (mut state, cities, _, _) = nine_points(26);
    let player = PlayerId(0);
    give(&mut state, player, &ROAD_COST);
    let road = state.grid().corner_edges(cities[0])[0];
    let events = state.apply(&Action::build_road(player, road)).unwrap();
    assert_eq!(events, vec![Event::RoadPlaced { player, edge: road }]);
    assert_eq!(state.phase(), Phase::Main);
    state.apply(&Action::end_turn(player)).unwrap();
    assert_eq!(state.phase(), Phase::Roll);
}

/// Plays one main-phase action chosen at random among the legal ones, preferring cities,
/// then settlements, then (half the time) roads, else ending the turn.
fn play_main_action(state: &mut GameState, picks: &mut Rng) -> Vec<Event> {
    let player = state.active_player();
    let cities = state.legal_city_corners();
    let corners = state.legal_corners();
    let edges = state.legal_edges();
    let action = if !cities.is_empty() {
        Action::build_city(player, pick(&cities, picks))
    } else if !corners.is_empty() {
        Action::build_settlement(player, pick(&corners, picks))
    } else if !edges.is_empty() && picks.below(2) == 0 {
        Action::build_road(player, pick(&edges, picks))
    } else {
        Action::end_turn(player)
    };
    state.apply(&action).expect("a legal action is accepted")
}

/// Checks that the queries list exactly the builds `apply` accepts.
fn assert_queries_match_apply(state: &GameState) {
    let player = state.active_player();
    let corners: HashSet<_> = state.legal_corners().into_iter().collect();
    let cities: HashSet<_> = state.legal_city_corners().into_iter().collect();
    for corner in state.grid().corners() {
        let settlement = Action::build_settlement(player, corner);
        assert_eq!(
            state.clone().apply(&settlement).is_ok(),
            corners.contains(&corner)
        );
        let city = Action::build_city(player, corner);
        assert_eq!(state.clone().apply(&city).is_ok(), cities.contains(&corner));
    }
    let edges: HashSet<_> = state.legal_edges().into_iter().collect();
    for edge in state.grid().edges() {
        let road = Action::build_road(player, edge);
        assert_eq!(state.clone().apply(&road).is_ok(), edges.contains(&edge));
    }
}

#[test]
fn random_turns_keep_the_queries_honest_and_every_card_accounted_for() {
    for seed in 0..20 {
        let mut state = after_setup(seed);
        let mut picks = Rng::new(Seed(seed ^ 0x7a11));
        let mut actions = 0;
        while actions < 300 {
            if state.phase() == Phase::Roll {
                state
                    .apply(&Action::roll(state.active_player(), thrown_dice(&state)))
                    .unwrap();
            }
            while matches!(state.phase(), Phase::Robber(_)) {
                robber::play_robber_step(&mut state, &mut picks);
            }
            if state.phase() != Phase::Main {
                break;
            }
            assert_queries_match_apply(&state);
            play_main_action(&mut state, &mut picks);
            actions += 1;

            let held: u32 = state.players().iter().map(|p| p.hand.total()).sum();
            assert_eq!(held + state.bank().total(), 5 * 19, "seed {seed}");
            for (seat, player) in state.players().iter().enumerate() {
                let id = PlayerId::from_index(seat);
                let settlements = count_buildings(&state, id, BuildingKind::Settlement);
                let cities = count_buildings(&state, id, BuildingKind::City);
                assert_eq!(player.pieces.settlements + settlements, 5);
                assert_eq!(player.pieces.cities + cities, 4);
            }
        }
        let json = serde_json::to_string(&state).unwrap();
        assert_eq!(serde_json::from_str::<GameState>(&json).unwrap(), state);
    }
}

/// The number of `kind` buildings `player` has on the board.
fn count_buildings(state: &GameState, player: PlayerId, kind: BuildingKind) -> u32 {
    let count = state
        .grid()
        .corners()
        .filter_map(|corner| state.building(corner))
        .filter(|building| building.owner == player && building.kind == kind)
        .count();
    u32::try_from(count).unwrap()
}

mod development_cards;
mod player_trade;
mod progress_cards;
mod robber;
mod trade;
