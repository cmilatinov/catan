//! Longest Road and Largest Army: who holds each, and how each player's count towards it
//! reads.

use crate::rules::game::{
    LARGEST_ARMY_MIN_KNIGHTS, LARGEST_ARMY_POINTS, LONGEST_ROAD_MIN_LENGTH, LONGEST_ROAD_POINTS,
};
use crate::rules::{GameState, PlayerId};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Award {
    LongestRoad,
    LargestArmy,
}

impl Award {
    pub(super) const ALL: [Award; 2] = [Award::LongestRoad, Award::LargestArmy];

    /// The awards `player` holds.
    pub(super) fn held_by(state: &GameState, player: PlayerId) -> Vec<Award> {
        Self::ALL
            .into_iter()
            .filter(|award| award.holder(state) == Some(player))
            .collect()
    }

    /// The texture key of the mark on the holder's scoreboard row.
    pub(super) fn icon(self) -> &'static str {
        match self {
            Award::LongestRoad => "icons/award_longest_road",
            Award::LargestArmy => "icons/award_largest_army",
        }
    }

    /// What the award counts.
    pub(super) fn counted(self) -> &'static str {
        match self {
            Award::LongestRoad => "Road length",
            Award::LargestArmy => "Knights played",
        }
    }

    /// `player`'s count, with the points it earns while they hold the award or what it
    /// takes to claim it while nobody does.
    pub(super) fn standing(self, state: &GameState, player: PlayerId) -> String {
        self.describe(self.count(state, player), self.holder(state), player)
    }

    fn describe(self, count: u32, holder: Option<PlayerId>, player: PlayerId) -> String {
        match holder {
            Some(holder) if holder == player => format!("{count} (+{} points)", self.points()),
            Some(_) => count.to_string(),
            None => format!("{count} (needs {})", self.minimum()),
        }
    }

    fn holder(self, state: &GameState) -> Option<PlayerId> {
        match self {
            Award::LongestRoad => state.longest_road_holder(),
            Award::LargestArmy => state.largest_army_holder(),
        }
    }

    /// The count the award is decided on: road length or knights played.
    fn count(self, state: &GameState, player: PlayerId) -> u32 {
        match self {
            Award::LongestRoad => {
                u32::try_from(state.road_length(player)).expect("a road length fits in u32")
            }
            Award::LargestArmy => state.knights_played(player),
        }
    }

    fn minimum(self) -> u32 {
        match self {
            Award::LongestRoad => {
                u32::try_from(LONGEST_ROAD_MIN_LENGTH).expect("the minimum road fits in u32")
            }
            Award::LargestArmy => LARGEST_ARMY_MIN_KNIGHTS,
        }
    }

    fn points(self) -> u32 {
        match self {
            Award::LongestRoad => LONGEST_ROAD_POINTS,
            Award::LargestArmy => LARGEST_ARMY_POINTS,
        }
    }
}

#[cfg(test)]
mod tests;
