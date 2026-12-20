use std::collections::HashMap;

use super::*;

const SEEDS: u64 = 500;

fn boards() -> impl Iterator<Item = Board> {
    (0..SEEDS).map(|seed| Board::from_seed(Seed(seed)))
}

#[test]
fn boards_have_the_standard_terrain() {
    for board in boards() {
        let mut counts: HashMap<Terrain, usize> = HashMap::new();
        for tile in &board.tiles {
            *counts.entry(tile.terrain).or_default() += 1;
        }
        for (terrain, count) in STANDARD_TERRAIN {
            assert_eq!(counts[&terrain], count, "{terrain:?}");
        }
        assert_eq!(board.tiles.len(), 19);
    }
}

#[test]
fn every_token_is_placed_once_and_none_on_the_desert() {
    for board in boards() {
        let mut tokens: Vec<u32> = Vec::new();
        for tile in &board.tiles {
            match (tile.terrain, tile.token) {
                (Terrain::Desert, token) => assert_eq!(token, None),
                (_, Some(token)) => tokens.push(token),
                (terrain, None) => panic!("{terrain:?} tile has no token"),
            }
        }
        tokens.sort_unstable();
        assert_eq!(tokens, STANDARD_TOKENS);
    }
}

#[test]
fn no_red_number_touches_another() {
    let grid = HexGrid::standard();
    for board in boards() {
        for tile in grid.tiles() {
            if !board.tile(tile).token.is_some_and(is_red_number) {
                continue;
            }
            for &neighbor in grid.tile_neighbors(tile) {
                assert!(
                    !board.tile(neighbor).token.is_some_and(is_red_number),
                    "red numbers touch on tiles {tile:?} and {neighbor:?}"
                );
            }
        }
    }
}

#[test]
fn the_robber_starts_on_the_desert() {
    for board in boards() {
        assert_eq!(board.tile(board.robber).terrain, Terrain::Desert);
    }
}

#[test]
fn nine_ports_sit_apart_on_coastal_edges() {
    let grid = HexGrid::standard();
    for board in boards() {
        assert_eq!(board.ports.len(), PORT_COUNT);
        for (i, port) in board.ports.iter().enumerate() {
            assert!(grid.is_coastal(port.edge));
            let corners = grid.edge_corners(port.edge);
            for other in &board.ports[i + 1..] {
                let other_corners = grid.edge_corners(other.edge);
                assert!(
                    !corners.iter().any(|c| other_corners.contains(c)),
                    "two ports share a corner"
                );
            }
        }
        let generic = board
            .ports
            .iter()
            .filter(|p| p.kind == PortKind::Generic)
            .count();
        assert_eq!(generic, 4);
        for resource in Resource::ALL {
            let count = board
                .ports
                .iter()
                .filter(|p| p.kind == PortKind::Special(resource))
                .count();
            assert_eq!(count, 1, "{resource:?}");
        }
    }
}

#[test]
fn port_ratios() {
    assert_eq!(PortKind::Generic.ratio(), 3);
    assert_eq!(PortKind::Special(Resource::Brick).ratio(), 2);
}

#[test]
fn the_same_seed_gives_the_same_board() {
    for seed in 0..50 {
        assert_eq!(Board::from_seed(Seed(seed)), Board::from_seed(Seed(seed)));
    }
}

#[test]
fn different_seeds_give_different_boards() {
    assert_ne!(Board::from_seed(Seed(1)), Board::from_seed(Seed(2)));
    let distinct: std::collections::HashSet<String> = boards()
        .map(|board| serde_json::to_string(&board).unwrap())
        .collect();
    assert_eq!(distinct.len(), SEEDS as usize);
}

#[test]
fn generation_draws_from_the_given_generator() {
    let grid = HexGrid::standard();
    let mut rng = Rng::new(Seed(5));
    let first = Board::generate(&grid, &mut rng);
    let second = Board::generate(&grid, &mut rng);
    assert_eq!(first, Board::from_seed(Seed(5)));
    assert_ne!(first, second);
}

#[test]
fn board_and_seed_round_trip_through_serde() {
    let board = Board::from_seed(Seed(123));
    let json = serde_json::to_string(&board).unwrap();
    assert_eq!(serde_json::from_str::<Board>(&json).unwrap(), board);

    let seed = Seed(u64::MAX);
    let json = serde_json::to_string(&seed).unwrap();
    assert_eq!(serde_json::from_str::<Seed>(&json).unwrap(), seed);
}
