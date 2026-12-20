//! Hex geometry of the board: tiles, corners and edges, their adjacency, and their
//! positions on the table plane.
//!
//! Tiles are pointy-top hexes in axial coordinates `(q, r)`. On the table plane (`x`, `z`)
//! a tile of radius `R` (centre to corner) sits at `x = sqrt(3) R (q + r / 2)`,
//! `z = 1.5 R r`, with corners at `(0, ±R)` and `(±sqrt(3)/2 R, ±R/2)` from its centre, the
//! same layout as the unit hex tile model.
//!
//! Every tile, corner and edge has one small id. A corner or edge shared by neighbouring
//! tiles has the same id from each of them, because ids are assigned by position: corners
//! by their point on an integer lattice, edges by their midpoint on the doubled lattice.
//! Ids are dense indices (`0..tile_count()` and so on) in a fixed order, so the same board
//! radius always gives the same ids.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use serde::{Deserialize, Serialize};

const SQRT_3: f32 = 1.732_050_8;

/// The radius, in tiles, of the standard 19-tile board.
pub const STANDARD_BOARD_RADIUS: i32 = 2;

/// An axial hex coordinate. The third cube coordinate is `s = -q - r`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct Axial {
    pub q: i32,
    pub r: i32,
}

impl Axial {
    /// The six neighbour directions, in the same order as the edges of a tile.
    pub const DIRECTIONS: [Axial; 6] = [
        Axial::new(0, 1),
        Axial::new(1, 0),
        Axial::new(1, -1),
        Axial::new(0, -1),
        Axial::new(-1, 0),
        Axial::new(-1, 1),
    ];

    pub const fn new(q: i32, r: i32) -> Self {
        Self { q, r }
    }

    pub const fn s(self) -> i32 {
        -self.q - self.r
    }

    /// The number of tile steps between two coordinates.
    pub fn distance(self, other: Axial) -> i32 {
        let dq = (self.q - other.q).abs();
        let dr = (self.r - other.r).abs();
        let ds = (self.s() - other.s()).abs();
        dq.max(dr).max(ds)
    }
}

impl std::ops::Add for Axial {
    type Output = Axial;

    fn add(self, other: Axial) -> Axial {
        Axial::new(self.q + other.q, self.r + other.r)
    }
}

/// A tile of the board, an index into [`HexGrid::tiles`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct TileId(pub u32);

/// A corner of the board, where settlements and cities go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct CornerId(pub u32);

/// An edge of the board, where roads and ports go.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub struct EdgeId(pub u32);

impl TileId {
    /// The id at `index` in the grid's tables.
    pub fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).expect("ids fit in u32"))
    }

    /// The position of this id in the grid's tables.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl CornerId {
    /// The id at `index` in the grid's tables.
    pub fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).expect("ids fit in u32"))
    }

    /// The position of this id in the grid's tables.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

impl EdgeId {
    /// The id at `index` in the grid's tables.
    pub fn from_index(index: usize) -> Self {
        Self(u32::try_from(index).expect("ids fit in u32"))
    }

    /// The position of this id in the grid's tables.
    pub fn index(self) -> usize {
        self.0 as usize
    }
}

/// A point on the table plane. `x` and `z` are the engine's horizontal axes.
#[derive(Debug, Clone, Copy, PartialEq, Default, Serialize, Deserialize)]
pub struct PlanePoint {
    pub x: f32,
    pub z: f32,
}

impl PlanePoint {
    pub const fn new(x: f32, z: f32) -> Self {
        Self { x, z }
    }

    pub fn distance_squared(self, other: PlanePoint) -> f32 {
        let dx = self.x - other.x;
        let dz = self.z - other.z;
        dx * dx + dz * dz
    }
}

/// A corner on the lattice of `sqrt(3)/2 R` by `R/2` steps. A tile centre `(q, r)` is at
/// `(2q + r, 3r)`.
type Lattice = (i32, i32);

/// Corner offsets from a tile centre on the lattice, from the corner at `+z` going towards
/// `+x`. Edge `k` of a tile joins corner `k` and corner `k + 1`.
const CORNER_OFFSETS: [Lattice; 6] = [(0, 2), (1, 1), (1, -1), (0, -2), (-1, -1), (-1, 1)];

fn tile_lattice(coord: Axial) -> Lattice {
    (2 * coord.q + coord.r, 3 * coord.r)
}

fn lattice_point(lattice: Lattice, tile_radius: f32) -> PlanePoint {
    PlanePoint::new(
        lattice.0 as f32 * SQRT_3 / 2.0 * tile_radius,
        lattice.1 as f32 * 0.5 * tile_radius,
    )
}

/// The tiles, corners and edges of a hexagonal board and how they touch.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HexGrid {
    radius: i32,
    tiles: Vec<Axial>,
    tile_ids: HashMap<Axial, TileId>,
    corners: Vec<Lattice>,
    edges: Vec<[CornerId; 2]>,
    tile_corners: Vec<[CornerId; 6]>,
    tile_edges: Vec<[EdgeId; 6]>,
    tile_neighbors: Vec<Vec<TileId>>,
    corner_tiles: Vec<Vec<TileId>>,
    corner_edges: Vec<Vec<EdgeId>>,
    edge_tiles: Vec<Vec<TileId>>,
}

impl HexGrid {
    /// The standard 19-tile board: 54 corners and 72 edges.
    pub fn standard() -> Self {
        Self::new(STANDARD_BOARD_RADIUS)
    }

    /// A hexagonal board of every tile within `radius` steps of the centre tile.
    ///
    /// # Panics
    /// If `radius` is negative.
    pub fn new(radius: i32) -> Self {
        assert!(radius >= 0, "board radius must not be negative");

        // Tiles row by row, from the lowest r, then by q.
        let mut tiles = Vec::new();
        for r in -radius..=radius {
            for q in -radius..=radius {
                let coord = Axial::new(q, r);
                if coord.distance(Axial::new(0, 0)) <= radius {
                    tiles.push(coord);
                }
            }
        }
        let tile_ids: HashMap<Axial, TileId> = tiles
            .iter()
            .enumerate()
            .map(|(i, &coord)| (coord, TileId::from_index(i)))
            .collect();

        // Corners and edges are numbered in lattice order, so ids depend only on position.
        let corner_keys = |coord: Axial| -> [Lattice; 6] {
            let (cx, cz) = tile_lattice(coord);
            CORNER_OFFSETS.map(|(dx, dz)| (cx + dx, cz + dz))
        };
        let edge_key = |a: Lattice, b: Lattice| -> Lattice { (a.0 + b.0, a.1 + b.1) };

        let mut corner_set = BTreeSet::new();
        let mut edge_set = BTreeMap::new();
        for &coord in &tiles {
            let keys = corner_keys(coord);
            for k in 0..6 {
                corner_set.insert(keys[k]);
                let (a, b) = (keys[k], keys[(k + 1) % 6]);
                edge_set.insert(edge_key(a, b), (a.min(b), a.max(b)));
            }
        }

        let corners: Vec<Lattice> = corner_set.into_iter().collect();
        let corner_ids: HashMap<Lattice, CornerId> = corners
            .iter()
            .enumerate()
            .map(|(i, &key)| (key, CornerId::from_index(i)))
            .collect();
        let edge_ids: HashMap<Lattice, EdgeId> = edge_set
            .keys()
            .enumerate()
            .map(|(i, &key)| (key, EdgeId::from_index(i)))
            .collect();
        let edges: Vec<[CornerId; 2]> = edge_set
            .values()
            .map(|(a, b)| [corner_ids[a], corner_ids[b]])
            .collect();

        let mut tile_corners = Vec::with_capacity(tiles.len());
        let mut tile_edges = Vec::with_capacity(tiles.len());
        let mut corner_tiles = vec![Vec::new(); corners.len()];
        let mut corner_edges = vec![Vec::new(); corners.len()];
        let mut edge_tiles = vec![Vec::new(); edges.len()];
        let mut tile_neighbors = Vec::with_capacity(tiles.len());

        for (i, &coord) in tiles.iter().enumerate() {
            let tile = TileId::from_index(i);
            let keys = corner_keys(coord);
            let these_corners = keys.map(|key| corner_ids[&key]);
            let these_edges: [EdgeId; 6] =
                std::array::from_fn(|k| edge_ids[&edge_key(keys[k], keys[(k + 1) % 6])]);
            for corner in these_corners {
                corner_tiles[corner.index()].push(tile);
            }
            for edge in these_edges {
                edge_tiles[edge.index()].push(tile);
            }
            tile_corners.push(these_corners);
            tile_edges.push(these_edges);
            tile_neighbors.push(
                Axial::DIRECTIONS
                    .iter()
                    .filter_map(|&dir| tile_ids.get(&(coord + dir)).copied())
                    .collect::<Vec<_>>(),
            );
        }
        for (i, [a, b]) in edges.iter().enumerate() {
            corner_edges[a.index()].push(EdgeId::from_index(i));
            corner_edges[b.index()].push(EdgeId::from_index(i));
        }

        Self {
            radius,
            tiles,
            tile_ids,
            corners,
            edges,
            tile_corners,
            tile_edges,
            tile_neighbors,
            corner_tiles,
            corner_edges,
            edge_tiles,
        }
    }

    pub fn radius(&self) -> i32 {
        self.radius
    }

    pub fn tile_count(&self) -> usize {
        self.tiles.len()
    }

    pub fn corner_count(&self) -> usize {
        self.corners.len()
    }

    pub fn edge_count(&self) -> usize {
        self.edges.len()
    }

    pub fn tiles(&self) -> impl Iterator<Item = TileId> {
        (0..self.tiles.len()).map(TileId::from_index)
    }

    pub fn corners(&self) -> impl Iterator<Item = CornerId> {
        (0..self.corners.len()).map(CornerId::from_index)
    }

    pub fn edges(&self) -> impl Iterator<Item = EdgeId> {
        (0..self.edges.len()).map(EdgeId::from_index)
    }

    /// The axial coordinate of a tile.
    pub fn coord(&self, tile: TileId) -> Axial {
        self.tiles[tile.index()]
    }

    /// The tile at an axial coordinate, if it is on the board.
    pub fn tile_at(&self, coord: Axial) -> Option<TileId> {
        self.tile_ids.get(&coord).copied()
    }

    /// The tiles sharing an edge with `tile`.
    pub fn tile_neighbors(&self, tile: TileId) -> &[TileId] {
        &self.tile_neighbors[tile.index()]
    }

    /// The six corners of a tile, from the corner at `+z` going towards `+x`.
    pub fn tile_corners(&self, tile: TileId) -> [CornerId; 6] {
        self.tile_corners[tile.index()]
    }

    /// The six edges of a tile; edge `k` joins corners `k` and `k + 1` of
    /// [`tile_corners`](Self::tile_corners).
    pub fn tile_edges(&self, tile: TileId) -> [EdgeId; 6] {
        self.tile_edges[tile.index()]
    }

    /// The one to three tiles touching a corner, by ascending id.
    pub fn corner_tiles(&self, corner: CornerId) -> &[TileId] {
        &self.corner_tiles[corner.index()]
    }

    /// The two or three edges meeting at a corner, by ascending id.
    pub fn corner_edges(&self, corner: CornerId) -> &[EdgeId] {
        &self.corner_edges[corner.index()]
    }

    /// The two corners an edge joins.
    pub fn edge_corners(&self, edge: EdgeId) -> [CornerId; 2] {
        self.edges[edge.index()]
    }

    /// The one or two tiles on either side of an edge, by ascending id.
    pub fn edge_tiles(&self, edge: EdgeId) -> &[TileId] {
        &self.edge_tiles[edge.index()]
    }

    /// Whether an edge lies on the coast: it borders a single tile.
    pub fn is_coastal(&self, edge: EdgeId) -> bool {
        self.edge_tiles[edge.index()].len() == 1
    }

    /// The coastal edges, by ascending id.
    pub fn coastal_edges(&self) -> Vec<EdgeId> {
        self.edges().filter(|&edge| self.is_coastal(edge)).collect()
    }

    /// The centre of a tile on the table plane, for tiles of `tile_radius`.
    pub fn tile_position(&self, tile: TileId, tile_radius: f32) -> PlanePoint {
        lattice_point(tile_lattice(self.coord(tile)), tile_radius)
    }

    /// The point of a corner on the table plane, for tiles of `tile_radius`.
    pub fn corner_position(&self, corner: CornerId, tile_radius: f32) -> PlanePoint {
        lattice_point(self.corners[corner.index()], tile_radius)
    }

    /// The midpoint of an edge on the table plane, for tiles of `tile_radius`.
    pub fn edge_position(&self, edge: EdgeId, tile_radius: f32) -> PlanePoint {
        let [a, b] = self.edge_corners(edge);
        let (a, b) = (self.corners[a.index()], self.corners[b.index()]);
        let doubled = lattice_point((a.0 + b.0, a.1 + b.1), tile_radius);
        PlanePoint::new(doubled.x / 2.0, doubled.z / 2.0)
    }

    /// The tile whose centre is nearest `point`. On the board this is the tile containing
    /// the point.
    pub fn nearest_tile(&self, point: PlanePoint, tile_radius: f32) -> TileId {
        nearest(self.tiles(), point, |tile| {
            self.tile_position(tile, tile_radius)
        })
    }

    /// The corner nearest `point`.
    pub fn nearest_corner(&self, point: PlanePoint, tile_radius: f32) -> CornerId {
        nearest(self.corners(), point, |corner| {
            self.corner_position(corner, tile_radius)
        })
    }

    /// The edge whose midpoint is nearest `point`.
    pub fn nearest_edge(&self, point: PlanePoint, tile_radius: f32) -> EdgeId {
        nearest(self.edges(), point, |edge| {
            self.edge_position(edge, tile_radius)
        })
    }
}

fn nearest<T: Copy>(
    items: impl Iterator<Item = T>,
    point: PlanePoint,
    position: impl Fn(T) -> PlanePoint,
) -> T {
    items
        .map(|item| (item, position(item).distance_squared(point)))
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(item, _)| item)
        .expect("a board has at least one tile, corner and edge")
}

#[cfg(test)]
mod tests;
