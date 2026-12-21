//! The physical dice: two dice thrown into a tray in the engine's physics, from starting
//! conditions drawn from the game's throw seed. When both rest, the faces pointing up are
//! the roll. A die that rests tilted, leaning on a wall or on the other die, has no clear
//! face, so the dice are thrown again from new conditions.
//!
//! The throw runs to rest in its own headless scene before anything is shown, and records
//! each die's pose on every physics step. The board plays the recording back, and online
//! play relays it as bytes so other machines replay the same tumble.

mod conditions;
mod faces;
mod recording;
mod simulation;
mod tray;

pub use conditions::{DieStart, ThrowConditions, ThrowDraws};
pub use faces::{up_face, UpFace};
pub use recording::{DiceFrame, DiceRecording, DiePose, RecordingError};
pub use simulation::{throw_dice, throw_with, DiceThrow, MAX_ATTEMPTS};
pub use tray::{DiceTray, TrayBox, TrayPoint};

/// Half the edge of a die, in world units.
pub const DIE_HALF_EXTENT: f32 = 0.25;

#[cfg(test)]
mod tests;
