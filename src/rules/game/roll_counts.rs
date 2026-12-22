//! How often each total of the two dice came up in a game.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::{Dice, HIGHEST_FACE, LOWEST_FACE};

/// How often one total was rolled.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RollCount {
    pub total: u32,
    pub count: u32,
}

/// The rolls of a game so far, counted by their total.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct RollCounts {
    /// Only the totals that came up, so a new game has none.
    by_total: BTreeMap<u32, u32>,
}

impl RollCounts {
    pub(super) fn add(&mut self, dice: Dice) {
        *self.by_total.entry(dice.total()).or_default() += 1;
    }

    /// How often `total` was rolled.
    pub fn of(&self, total: u32) -> u32 {
        self.by_total.get(&total).copied().unwrap_or_default()
    }

    /// The number of rolls of any total.
    pub fn rolls(&self) -> u32 {
        self.by_total.values().sum()
    }

    /// Every total two dice can show, from the lowest up, those never rolled included.
    pub fn iter(&self) -> impl Iterator<Item = RollCount> + '_ {
        (2 * LOWEST_FACE..=2 * HIGHEST_FACE).map(|total| RollCount {
            total,
            count: self.of(total),
        })
    }

    /// How often fair dice show `total` on average in as many rolls.
    pub fn expected(&self, total: u32) -> f32 {
        let faces = || LOWEST_FACE..=HIGHEST_FACE;
        let pairs = faces().flat_map(|first| faces().map(move |second| Dice { first, second }));
        let showing = pairs.clone().filter(|dice| dice.total() == total).count();
        self.rolls() as f32 * showing as f32 / pairs.count() as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn counts(rolls: &[Dice]) -> RollCounts {
        let mut counts = RollCounts::default();
        for &dice in rolls {
            counts.add(dice);
        }
        counts
    }

    fn dice(first: u32, second: u32) -> Dice {
        Dice { first, second }
    }

    #[test]
    fn rolls_of_the_same_total_count_together() {
        let counts = counts(&[dice(2, 6), dice(4, 4), dice(1, 1)]);
        assert_eq!(counts.of(8), 2);
        assert_eq!(counts.of(2), 1);
        assert_eq!(counts.of(7), 0);
        assert_eq!(counts.rolls(), 3);
    }

    #[test]
    fn every_total_is_listed_in_order_before_the_first_roll() {
        let counts = RollCounts::default();
        let totals: Vec<u32> = counts.iter().map(|roll| roll.total).collect();
        assert_eq!(totals, (2..=12).collect::<Vec<u32>>());
        assert!(counts.iter().all(|roll| roll.count == 0));
        assert_eq!(counts.expected(7), 0.0);
    }

    #[test]
    fn fair_dice_show_each_total_by_its_share_of_the_faces() {
        let counts = counts(&[dice(3, 4); 36]);
        assert_eq!(counts.expected(2), 1.0);
        assert_eq!(counts.expected(7), 6.0);
        assert_eq!(counts.expected(12), 1.0);
        let all: f32 = counts.iter().map(|roll| counts.expected(roll.total)).sum();
        assert!((all - 36.0).abs() < 0.001);
    }
}
