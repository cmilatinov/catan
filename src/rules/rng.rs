//! The seeded random generator every rule draws from.
//!
//! A SplitMix64 generator: one `u64` of state, so the whole generator serializes with the
//! game state and a seed plus an action list replays a game exactly.

use serde::{Deserialize, Serialize};

/// The value a game's randomness starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct Seed(pub u64);

/// The value one throw of the dice starts from. The dice simulation turns it into the dice's
/// starting position and spin; the rules never turn it into dice values.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ThrowSeed {
    pub value: u64,
}

/// A SplitMix64 generator. Its state is the only thing it holds, so two generators with the
/// same state produce the same sequence.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Rng {
    state: u64,
}

impl Rng {
    pub fn new(seed: Seed) -> Self {
        Self { state: seed.0 }
    }

    pub fn next_u64(&mut self) -> u64 {
        self.state = self.state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }

    /// The starting conditions of the next throw of the dice.
    pub fn throw_seed(&mut self) -> ThrowSeed {
        ThrowSeed {
            value: self.next_u64(),
        }
    }

    /// A uniformly distributed value in `0..bound`, without modulo bias (Lemire's method).
    ///
    /// # Panics
    /// If `bound` is zero.
    pub fn below(&mut self, bound: u32) -> u32 {
        assert!(bound > 0, "Rng::below needs a non-zero bound");
        let threshold = bound.wrapping_neg() % bound;
        loop {
            let product = (self.next_u64() >> 32) * u64::from(bound);
            if (product as u32) >= threshold {
                return (product >> 32) as u32;
            }
        }
    }

    /// Shuffles `items` in place with a Fisher-Yates shuffle.
    pub fn shuffle<T>(&mut self, items: &mut [T]) {
        for i in (1..items.len()).rev() {
            let j = self.below(i as u32 + 1) as usize;
            items.swap(i, j);
        }
    }
}

#[cfg(test)]
mod tests;
