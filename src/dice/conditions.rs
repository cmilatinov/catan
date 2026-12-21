//! A throw's starting conditions, drawn from the game's throw seed.

use std::f32::consts::TAU;

use nalgebra::{Quaternion, UnitQuaternion};
use nalgebra_glm::Vec3;

use crate::rules::{Rng, Seed, ThrowSeed};

use super::tray::{DiceTray, TrayPoint};

/// How far in from the tray's near wall the dice leave the hand.
const HAND_INSET: f32 = 0.9;
/// The lowest and highest the dice start above the floor.
const LOWEST_DROP: f32 = 0.8;
const HIGHEST_DROP: f32 = 1.6;
/// How far apart the two dice start across the tray, at least.
const DICE_SPACING: f32 = 0.65;
/// How fast the dice leave the hand along the tray, and across it at most, in world units
/// per second.
const SLOWEST_THROW: f32 = 7.0;
const FASTEST_THROW: f32 = 11.0;
const MOST_SIDEWAYS_THROW: f32 = 1.5;
/// How fast the dice spin as they leave the hand, in radians per second.
const SLOWEST_SPIN: f32 = 8.0;
const FASTEST_SPIN: f32 = 20.0;

/// Where a die leaves the hand, how it is turned, and how it moves and spins as it goes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DieStart {
    pub position: Vec3,
    pub rotation: UnitQuaternion<f32>,
    /// Linear velocity, in world units per second.
    pub velocity: Vec3,
    /// Angular velocity, in radians per second about each world axis.
    pub spin: Vec3,
}

/// Everything that decides how a throw lands: how each die leaves the hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThrowConditions {
    pub first: DieStart,
    pub second: DieStart,
}

/// The starting conditions of a throw and of each rethrow, drawn in turn from one seed, so
/// the same seed always throws, and rethrows, the same way.
pub struct ThrowDraws {
    rng: Rng,
}

impl ThrowDraws {
    pub fn new(seed: ThrowSeed) -> Self {
        Self {
            rng: Rng::new(Seed(seed.value)),
        }
    }

    /// The conditions of the next throw into `tray`.
    pub fn next(&mut self, tray: &DiceTray) -> ThrowConditions {
        let across = self.between(-0.15, 0.15) * tray.half_width;
        let gap = DICE_SPACING + self.between(0.0, 0.15);
        ThrowConditions {
            first: self.die_start(tray, across - gap * 0.5),
            second: self.die_start(tray, across + gap * 0.5),
        }
    }

    fn die_start(&mut self, tray: &DiceTray, across: f32) -> DieStart {
        let position = tray.world(TrayPoint {
            along: -tray.half_length + HAND_INSET + self.between(0.0, 0.4),
            up: self.between(LOWEST_DROP, HIGHEST_DROP),
            across,
        });
        DieStart {
            position,
            rotation: self.rotation(),
            velocity: self.velocity(tray),
            spin: self.spin(),
        }
    }

    /// A throw along the tray, a little to one side.
    fn velocity(&mut self, tray: &DiceTray) -> Vec3 {
        tray.world_direction(TrayPoint {
            along: self.between(SLOWEST_THROW, FASTEST_THROW),
            up: 0.0,
            across: self.between(-MOST_SIDEWAYS_THROW, MOST_SIDEWAYS_THROW),
        })
    }

    /// A spin about an axis drawn evenly from every direction.
    fn spin(&mut self) -> Vec3 {
        let height = self.between(-1.0, 1.0);
        let turn = self.unit() * TAU;
        let ring = (1.0 - height * height).sqrt();
        let axis = Vec3::new(ring * turn.cos(), height, ring * turn.sin());
        axis * self.between(SLOWEST_SPIN, FASTEST_SPIN)
    }

    /// A rotation drawn evenly from every rotation (Shoemake's method).
    fn rotation(&mut self) -> UnitQuaternion<f32> {
        let split = self.unit();
        let first_turn = self.unit() * TAU;
        let second_turn = self.unit() * TAU;
        let low = (1.0 - split).sqrt();
        let high = split.sqrt();
        UnitQuaternion::from_quaternion(Quaternion::new(
            high * second_turn.cos(),
            low * first_turn.sin(),
            low * first_turn.cos(),
            high * second_turn.sin(),
        ))
    }

    fn between(&mut self, low: f32, high: f32) -> f32 {
        low + (high - low) * self.unit()
    }

    /// A value in `0..1` with 24 bits of precision.
    fn unit(&mut self) -> f32 {
        (self.rng.next_u64() >> 40) as f32 / (1u64 << 24) as f32
    }
}
