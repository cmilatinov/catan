use super::*;
use crate::rules::board::{Board, MapChoice, MapStyle};
use crate::rules::Seed;

const SEEDS: u64 = 300;

fn maps(style: MapStyle) -> impl Iterator<Item = Board> {
    (0..SEEDS).map(move |seed| {
        Board::from_choice(MapChoice {
            seed: Seed(seed),
            style,
        })
    })
}

#[test]
fn the_dots_count_the_rolls_of_each_number() {
    let counted: Vec<u32> = (2..=12).map(pips).collect();
    assert_eq!(counted, [1, 2, 3, 4, 5, 6, 5, 4, 3, 2, 1]);
}

#[test]
fn a_balanced_map_has_no_clumps_and_no_corner_too_good() {
    let grid = HexGrid::standard();
    for map in maps(MapStyle::Balanced) {
        assert!(best_corner_pips(&grid, &map.tiles) <= MOST_CORNER_PIPS);
        for tile in grid.tiles() {
            let own = map.tile(tile);
            let neighbors = || {
                grid.tile_neighbors(tile)
                    .iter()
                    .map(|&other| map.tile(other))
            };
            let same_land = neighbors().filter(|other| other.terrain == own.terrain);
            assert!(same_land.count() <= 1);
            assert!(own.token.is_none() || neighbors().all(|other| other.token != own.token));
        }
    }
}

#[test]
fn a_balanced_map_gives_every_resource_its_share_of_the_rolls() {
    for map in maps(MapStyle::Balanced) {
        for resource in Resource::ALL {
            let share = match resource {
                Resource::Wood | Resource::Wheat | Resource::Sheep => 11..=14,
                Resource::Brick | Resource::Stone => 8..=11,
            };
            let pips = resource_pips(&map.tiles, resource);
            assert!(share.contains(&pips), "{resource:?} has {pips}");
        }
    }
}

#[test]
fn a_balanced_map_is_the_same_for_the_same_seed_and_differs_between_seeds() {
    let first: Vec<Board> = maps(MapStyle::Balanced).take(20).collect();
    let again: Vec<Board> = maps(MapStyle::Balanced).take(20).collect();
    assert_eq!(first, again);
    assert!(first.windows(2).all(|pair| pair[0] != pair[1]));
}
