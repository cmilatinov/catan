//! A throw's starting conditions, drawn from the game's throw seed.

use std::f32::consts::TAU;

use nalgebra::{Quaternion, UnitQuaternion};
use nalgebra_glm::Vec3;

use crate::rules::{Rng, Seed, ThrowSeed};

use super::tray::DiceTray;

/// How far in from the tray's -X wall the dice leave the hand.
const HAND_INSET: f32 = 0.9;
/// The lowest and highest the dice start above the floor.
const LOWEST_DROP: f32 = 0.8;
const HIGHEST_DROP: f32 = 1.6;
/// How far apart the two dice start across the tray, at least.
const DICE_SPACING: f32 = 0.65;
/// The push along +X and across, in world units per second squared, while it lasts.
const LEAST_PUSH: f32 = 48.0;
const MOST_PUSH: f32 = 68.0;
const MOST_SIDEWAYS_PUSH: f32 = 4.0;

/// Where a die leaves the hand and how it is turned.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DieStart {
    pub position: Vec3,
    pub rotation: UnitQuaternion<f32>,
}

/// Everything that decides how a throw lands: where each die starts, and the push that
/// throws them, as an acceleration on both dice for the first steps of the throw.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ThrowConditions {
    pub first: DieStart,
    pub second: DieStart,
    pub push: Vec3,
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
            push: Vec3::new(
                self.between(LEAST_PUSH, MOST_PUSH),
                0.0,
                self.between(-MOST_SIDEWAYS_PUSH, MOST_SIDEWAYS_PUSH),
            ),
        }
    }

    fn die_start(&mut self, tray: &DiceTray, across: f32) -> DieStart {
        let along = -tray.half_length + HAND_INSET + self.between(0.0, 0.4);
        let height = self.between(LOWEST_DROP, HIGHEST_DROP);
        DieStart {
            position: tray.floor_centre + Vec3::new(along, height, across),
            rotation: self.rotation(),
        }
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
