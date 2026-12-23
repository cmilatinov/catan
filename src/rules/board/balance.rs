//! What makes a map balanced, whoever settles where: land, numbers and resources lie spread
//! out, and no corner is much better than the rest. The checks use whole numbers only, so
//! every machine draws the same map from a seed.

use super::{is_red_number, Resource, Terrain, Tile};
use crate::rules::hex::{CornerId, HexGrid, TileId};
use crate::rules::rng::Rng;

/// The most ways the dice can pay one corner, out of 36. Three tiles on a random map reach 13.
pub const MOST_CORNER_PIPS: u32 = 11;
/// How far the ways to roll a resource may lie from its share of all of them.
const MOST_SHARE_ERROR: u32 = 2;

/// How many of the 36 rolls of two dice show `token`: the dots under its number.
pub fn pips(token: u32) -> u32 {
    6 - token.abs_diff(7)
}

/// The pips of all the tiles that produce `resource`.
pub fn resource_pips(tiles: &[Tile], resource: Resource) -> u32 {
    producing(tiles, resource).map(tile_pips).sum()
}

/// The pips of the best corner.
pub fn best_corner_pips(grid: &HexGrid, tiles: &[Tile]) -> u32 {
    let pips = grid
        .corners()
        .map(|corner| corner_pips(grid, tiles, corner));
    pips.max().unwrap_or_default()
}

fn corner_pips(grid: &HexGrid, tiles: &[Tile], corner: CornerId) -> u32 {
    let around = grid.corner_tiles(corner).iter();
    around.map(|tile| tile_pips(&tiles[tile.index()])).sum()
}

fn tile_pips(tile: &Tile) -> u32 {
    tile.token.map_or(0, pips)
}

/// Whether every tile has at most one neighbor of its own terrain, so no land lies in a clump.
pub(super) fn terrain_spread(grid: &HexGrid, terrain: &[Terrain]) -> bool {
    grid.tiles().all(|tile| {
        let own = terrain[tile.index()];
        let same = |&&other: &&TileId| terrain[other.index()] == own;
        grid.tile_neighbors(tile).iter().filter(same).count() <= 1
    })
}

/// How many swaps of two numbers one deal gets before the numbers are dealt again.
const SWAPS_PER_DEAL: u32 = 400;

/// Swaps numbers between `tiles` until they are spread, and returns whether they came to be.
/// A swap that makes things worse is taken back.
pub(super) fn spread_numbers(grid: &HexGrid, tiles: &mut [Tile], rng: &mut Rng) -> bool {
    let numbered: Vec<usize> = (0..tiles.len())
        .filter(|&tile| tiles[tile].token.is_some())
        .collect();
    let mut left = problems(grid, tiles);
    for _ in 0..SWAPS_PER_DEAL {
        if left == 0 {
            return true;
        }
        let mut pick = || numbered[rng.below(numbered.len() as u32) as usize];
        let (first, second) = (pick(), pick());
        swap_numbers(tiles, first, second);
        let after = problems(grid, tiles);
        if after <= left {
            left = after;
        } else {
            swap_numbers(tiles, first, second);
        }
    }
    left == 0
}

fn swap_numbers(tiles: &mut [Tile], first: usize, second: usize) {
    let token = tiles[first].token;
    tiles[first].token = tiles[second].token;
    tiles[second].token = token;
}

/// How far the numbers on `tiles` are from spread: 0 with the reds apart, no number beside
/// itself or twice on one resource, a fair share of the rolls for every resource and no corner
/// too good.
fn problems(grid: &HexGrid, tiles: &[Tile]) -> u32 {
    let resources = Resource::ALL.into_iter();
    let resources = resources.map(|made| share_error(tiles, made) + repeats(tiles, made));
    touching(grid, tiles) + too_good(grid, tiles) + resources.sum::<u32>()
}

/// The pairs of neighbors with the same number or with a red number each.
fn touching(grid: &HexGrid, tiles: &[Tile]) -> u32 {
    let clash = |first: u32, second: u32| {
        first == second || (is_red_number(first) && is_red_number(second))
    };
    let clashes = |tile: TileId| {
        let own = tiles[tile.index()].token;
        let others = grid.tile_neighbors(tile).iter();
        let others = others.filter(|&&other| other > tile);
        let tokens = others.filter_map(|other| own.zip(tiles[other.index()].token));
        tokens.filter(|&(own, other)| clash(own, other)).count() as u32
    };
    grid.tiles().map(clashes).sum()
}

/// The pips above [`MOST_CORNER_PIPS`] of all corners together.
fn too_good(grid: &HexGrid, tiles: &[Tile]) -> u32 {
    let above = |corner| corner_pips(grid, tiles, corner).saturating_sub(MOST_CORNER_PIPS);
    grid.corners().map(above).sum()
}

/// How far the rolls that pay `resource` lie outside [`MOST_SHARE_ERROR`] of the average for as
/// many tiles.
fn share_error(tiles: &[Tile], resource: Resource) -> u32 {
    let numbered = tiles.iter().filter(|tile| tile.token.is_some()).count() as u32;
    let count = producing(tiles, resource).count() as u32;
    let all: u32 = tiles.iter().map(tile_pips).sum();
    // Compared times the number of tiles, which keeps the average whole.
    let error = (resource_pips(tiles, resource) * numbered).abs_diff(all * count);
    error
        .saturating_sub(MOST_SHARE_ERROR * numbered)
        .div_ceil(numbered)
}

/// How many tiles of `resource` have the number of an earlier one.
fn repeats(tiles: &[Tile], resource: Resource) -> u32 {
    let made = producing(tiles, resource).enumerate();
    let repeated = |&(index, tile): &(usize, &Tile)| {
        let mut earlier = producing(tiles, resource).take(index);
        earlier.any(|other| other.token == tile.token)
    };
    made.filter(repeated).count() as u32
}

fn producing(tiles: &[Tile], resource: Resource) -> impl Iterator<Item = &Tile> {
    let made = move |tile: &&Tile| tile.terrain.resource() == Some(resource);
    tiles.iter().filter(made)
}

#[cfg(test)]
mod tests;
