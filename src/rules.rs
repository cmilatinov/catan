//! Catan's rules, in pure Rust with no engine types, so tests drive them without the engine
//! and networked play can reuse them.

pub mod board;
pub mod hex;
pub mod rng;

pub use board::{Board, Port, PortKind, Resource, Terrain, Tile};
pub use hex::{Axial, CornerId, EdgeId, HexGrid, PlanePoint, TileId};
pub use rng::{Rng, Seed};

#[cfg(test)]
mod tests;
