//! Catan's rules, in pure Rust with no engine types, so tests drive them without the engine
//! and networked play can reuse them.

pub mod board;
pub mod game;
pub mod hex;
pub mod rng;

pub use board::{Board, MapChoice, MapStyle, Port, PortKind, Resource, Terrain, Tile};
pub use game::{
    Action, ActionKind, Building, BuildingKind, DevelopmentCard, Dice, Event, GameState,
    HeldDevelopmentCard, Knight, NewGameError, Phase, Pieces, Player, PlayerColor, PlayerId,
    Rejection, ResourceCounts, RobberStep, RollCount, RollCounts, Seat, SetupStep, TradeAnswer,
    TradeOffer, TradeRatios, HIGHEST_FACE, LOWEST_FACE,
};
pub use hex::{Axial, CornerId, EdgeId, HexGrid, PlanePoint, TileId};
pub use rng::{Rng, Seed, ThrowSeed};

#[cfg(test)]
mod tests;
