//! The standard randomized board: terrain, number tokens, the robber and the ports.

use serde::{Deserialize, Serialize};

use super::hex::{EdgeId, HexGrid, TileId};
use super::rng::{Rng, Seed};

pub mod balance;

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

/// How the land and the numbers of a map are laid out.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MapStyle {
    /// Spread out, so no place on the map is much better than the rest; see [`balance`].
    #[default]
    Balanced,
    /// As shuffled. Only two reds, 6 and 8, never touch.
    Random,
}

impl MapStyle {
    pub const ALL: [Self; 2] = [Self::Balanced, Self::Random];
}

/// What a map is drawn from. The same choice gives the same map and game on every machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct MapChoice {
    pub seed: Seed,
    pub style: MapStyle,
}

impl MapChoice {
    /// The map shuffled from `seed`.
    pub fn random(seed: Seed) -> Self {
        Self {
            seed,
            style: MapStyle::Random,
        }
    }
}

/// How many deals of the numbers a balanced map tries on one layout of its land before it
/// shuffles the land again.
const DEALS_PER_LAND: u32 = 4;

/// A generated board. Tile, corner and edge ids are those of [`HexGrid::standard`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Board {
    /// Indexed by [`TileId`].
    pub tiles: Vec<Tile>,
    pub robber: TileId,
    pub ports: Vec<Port>,
}

impl Board {
    /// Generates a random board from a fresh generator for `seed`.
    pub fn from_seed(seed: Seed) -> Self {
        Self::from_choice(MapChoice::random(seed))
    }

    /// Generates the board of `choice` from a fresh generator.
    pub fn from_choice(choice: MapChoice) -> Self {
        let mut rng = Rng::new(choice.seed);
        Self::in_style(choice.style, &HexGrid::standard(), &mut rng)
    }

    /// Generates a standard board in `style`, drawing all its randomness from `rng`.
    pub fn in_style(style: MapStyle, grid: &HexGrid, rng: &mut Rng) -> Self {
        match style {
            MapStyle::Random => Self::generate(grid, rng),
            MapStyle::Balanced => Self::generate_balanced(grid, rng),
        }
    }

    /// Generates a balanced standard board: shuffles the land until it is spread, and swaps the
    /// shuffled numbers until they are, as [`balance`] defines it.
    fn generate_balanced(grid: &HexGrid, rng: &mut Rng) -> Self {
        loop {
            let terrain = shuffled_terrain(grid, rng);
            if !balance::terrain_spread(grid, &terrain) {
                continue;
            }
            for _ in 0..DEALS_PER_LAND {
                let mut tiles = deal_tokens(&terrain, rng);
                if balance::spread_numbers(grid, &mut tiles, rng) {
                    return Self::with_tiles(tiles, grid, rng);
                }
            }
        }
    }

    /// Generates a random standard board, drawing all its randomness from `rng`.
    ///
    /// Terrain is shuffled over the 19 tiles, then the tokens over the 18 non-desert tiles,
    /// redrawn until no 6 or 8 touches another 6 or 8. The robber starts on the desert.
    /// Nine ports go on random coastal edges, no two sharing a corner, with their kinds
    /// shuffled.
    ///
    /// # Panics
    /// If `grid` is not the standard 19-tile board.
    pub fn generate(grid: &HexGrid, rng: &mut Rng) -> Self {
        let terrain = shuffled_terrain(grid, rng);
        loop {
            let tiles = deal_tokens(&terrain, rng);
            let tokens: Vec<Option<u32>> = tiles.iter().map(|tile| tile.token).collect();
            if red_numbers_apart(grid, &tokens) {
                return Self::with_tiles(tiles, grid, rng);
            }
        }
    }

    /// The board of `tiles`, with the robber on the desert and shuffled ports.
    fn with_tiles(tiles: Vec<Tile>, grid: &HexGrid, rng: &mut Rng) -> Self {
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

fn shuffled_terrain(grid: &HexGrid, rng: &mut Rng) -> Vec<Terrain> {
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
    terrain
}

/// Shuffles the number tokens over the tiles of `terrain` other than the desert.
fn deal_tokens(terrain: &[Terrain], rng: &mut Rng) -> Vec<Tile> {
    let mut tokens = STANDARD_TOKENS;
    rng.shuffle(&mut tokens);
    let mut draw = tokens.into_iter();
    let deal = |&terrain: &Terrain| Tile {
        terrain,
        token: (terrain != Terrain::Desert)
            .then(|| draw.next().expect("a token for every tile but the desert")),
    };
    terrain.iter().map(deal).collect()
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
