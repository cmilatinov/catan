//! The standard randomized board: terrain, number tokens, the robber and the ports.

use serde::{Deserialize, Serialize};

use super::hex::{EdgeId, HexGrid, TileId};
use super::rng::{Rng, Seed};

/// A resource card.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Resource {
    Wood,
    Wheat,
    Sheep,
    Brick,
    Stone,
}

impl Resource {
    pub const ALL: [Resource; 5] = [
        Resource::Wood,
        Resource::Wheat,
        Resource::Sheep,
        Resource::Brick,
        Resource::Stone,
    ];
}

/// What a tile is, named after the tile art.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Terrain {
    Forest,
    Wheat,
    Sheep,
    Brick,
    Stone,
    Desert,
}

impl Terrain {
    pub const ALL: [Terrain; 6] = [
        Terrain::Forest,
        Terrain::Wheat,
        Terrain::Sheep,
        Terrain::Brick,
        Terrain::Stone,
        Terrain::Desert,
    ];

    /// The resource the tile produces; the desert produces none.
    pub fn resource(self) -> Option<Resource> {
        match self {
            Terrain::Forest => Some(Resource::Wood),
            Terrain::Wheat => Some(Resource::Wheat),
            Terrain::Sheep => Some(Resource::Sheep),
            Terrain::Brick => Some(Resource::Brick),
            Terrain::Stone => Some(Resource::Stone),
            Terrain::Desert => None,
        }
    }
}

/// The terrain of the standard board, before shuffling.
pub const STANDARD_TERRAIN: [(Terrain, usize); 6] = [
    (Terrain::Forest, 4),
    (Terrain::Wheat, 4),
    (Terrain::Sheep, 4),
    (Terrain::Brick, 3),
    (Terrain::Stone, 3),
    (Terrain::Desert, 1),
];

/// The number tokens of the standard board, before shuffling.
pub const STANDARD_TOKENS: [u32; 18] = [2, 3, 3, 4, 4, 5, 5, 6, 6, 8, 8, 9, 9, 10, 10, 11, 11, 12];

/// The number of ports on the standard board.
pub const PORT_COUNT: usize = 9;

/// Whether a token is a red number, 6 or 8, which may not touch another red number.
pub fn is_red_number(token: u32) -> bool {
    token == 6 || token == 8
}

/// What a port trades.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum PortKind {
    /// Three of any one resource for one of any other.
    Generic,
    /// Two of this resource for one of any other.
    Special(Resource),
}

impl PortKind {
    /// How many cards the port takes for one.
    pub fn ratio(self) -> u32 {
        match self {
            PortKind::Generic => 3,
            PortKind::Special(_) => 2,
        }
    }
}

/// A port on a coastal edge; buildings on either corner of the edge use it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Port {
    pub edge: EdgeId,
    pub kind: PortKind,
}

/// One tile of the board.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tile {
    pub terrain: Terrain,
    /// The number token, 2 to 12; the desert has none.
    pub token: Option<u32>,
}

/// A generated board. Tile, corner and edge ids are those of [`HexGrid::standard`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    /// Indexed by [`TileId`].
    pub tiles: Vec<Tile>,
    pub robber: TileId,
    pub ports: Vec<Port>,
}

impl Board {
    /// Generates a board from a fresh generator for `seed`.
    pub fn from_seed(seed: Seed) -> Self {
        Self::generate(&HexGrid::standard(), &mut Rng::new(seed))
    }

    /// Generates a standard board, drawing all its randomness from `rng`.
    ///
    /// Terrain is shuffled over the 19 tiles, then the tokens over the 18 non-desert tiles,
    /// redrawn until no 6 or 8 touches another 6 or 8. The robber starts on the desert.
    /// Nine ports go on random coastal edges, no two sharing a corner, with their kinds
    /// shuffled.
    ///
    /// # Panics
    /// If `grid` is not the standard 19-tile board.
    pub fn generate(grid: &HexGrid, rng: &mut Rng) -> Self {
        let mut terrain: Vec<Terrain> = STANDARD_TERRAIN
            .iter()
            .flat_map(|&(terrain, count)| std::iter::repeat_n(terrain, count))
            .collect();
        assert_eq!(
            terrain.len(),
            grid.tile_count(),
            "the standard board needs the standard grid"
        );
        rng.shuffle(&mut terrain);

        let tokens = loop {
            let mut tokens = STANDARD_TOKENS;
            rng.shuffle(&mut tokens);
            let mut draw = tokens.into_iter();
            let placed: Vec<Option<u32>> = terrain
                .iter()
                .map(|&t| (t != Terrain::Desert).then(|| draw.next().unwrap()))
                .collect();
            if red_numbers_apart(grid, &placed) {
                break placed;
            }
        };

        let tiles: Vec<Tile> = terrain
            .iter()
            .zip(tokens)
            .map(|(&terrain, token)| Tile { terrain, token })
            .collect();
        let robber = grid
            .tiles()
            .find(|tile| tiles[tile.index()].terrain == Terrain::Desert)
            .expect("the standard terrain has a desert");

        Self {
            tiles,
            robber,
            ports: generate_ports(grid, rng),
        }
    }

    pub fn tile(&self, tile: TileId) -> &Tile {
        &self.tiles[tile.index()]
    }
}

fn red_numbers_apart(grid: &HexGrid, tokens: &[Option<u32>]) -> bool {
    let red = |tile: TileId| tokens[tile.index()].is_some_and(is_red_number);
    grid.tiles()
        .filter(|&tile| red(tile))
        .all(|tile| !grid.tile_neighbors(tile).iter().any(|&n| red(n)))
}

/// Picks nine coastal edges, no two sharing a corner, and deals the port kinds onto them.
///
/// The coast is a ring of 30 edges, and any set of coastal edges where no two touch that
/// cannot take another edge holds at least 10, so a greedy pick over a shuffled coast
/// always finds nine.
fn generate_ports(grid: &HexGrid, rng: &mut Rng) -> Vec<Port> {
    let mut coast = grid.coastal_edges();
    rng.shuffle(&mut coast);
    let mut edges: Vec<EdgeId> = Vec::with_capacity(PORT_COUNT);
    for edge in coast {
        let corners = grid.edge_corners(edge);
        let touches = edges
            .iter()
            .any(|&e| grid.edge_corners(e).iter().any(|c| corners.contains(c)));
        if !touches {
            edges.push(edge);
            if edges.len() == PORT_COUNT {
                break;
            }
        }
    }
    assert_eq!(edges.len(), PORT_COUNT, "the coast has room for every port");
    edges.sort_unstable();

    let mut kinds: Vec<PortKind> = std::iter::repeat_n(PortKind::Generic, 4)
        .chain(Resource::ALL.map(PortKind::Special))
        .collect();
    rng.shuffle(&mut kinds);

    edges
        .into_iter()
        .zip(kinds)
        .map(|(edge, kind)| Port { edge, kind })
        .collect()
}

#[cfg(test)]
mod tests;
