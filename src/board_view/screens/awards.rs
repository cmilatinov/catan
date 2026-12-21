//! The scoreboard's award columns and footer: each player's road length and knights
//! played, and who holds Longest Road and Largest Army.

use calyx_engine::ui::UiPoint;

use crate::rules::game::{
    LARGEST_ARMY_MIN_KNIGHTS, LARGEST_ARMY_POINTS, LONGEST_ROAD_MIN_LENGTH, LONGEST_ROAD_POINTS,
};
use crate::rules::{GameState, PlayerId};

use super::super::style::{radius, BADGE, CAPTION, COLUMN, GOLD, INK, MUTED};
use super::{colour_name, Screen};

/// The scoreboard width the award columns add.
pub(super) const COLUMNS_WIDTH: f32 = 164.0;
/// The scoreboard height the award footer adds.
pub(super) const FOOTER_HEIGHT: f32 = 58.0;

const COLUMN_HEIGHT: f32 = 24.0;
const FOOTER_LINE_HEIGHT: f32 = 24.0;
const ROAD_COLUMN_WIDTH: f32 = 70.0;
const KNIGHTS_COLUMN_WIDTH: f32 = 84.0;
const COLUMN_GAP: f32 = 6.0;
const BADGE_PADDING: f32 = 5.0;

/// A scoreboard award.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Award {
    LongestRoad,
    LargestArmy,
}

/// Who holds an award and the count that holds it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Standing {
    holder: Option<PlayerId>,
    count: u32,
}

impl Award {
    const ALL: [Award; 2] = [Award::LongestRoad, Award::LargestArmy];

    fn name(self) -> &'static str {
        match self {
            Award::LongestRoad => "Longest Road",
            Award::LargestArmy => "Largest Army",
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

    fn standing(self, state: &GameState) -> Standing {
        let holder = self.holder(state);
        Standing {
            holder,
            count: holder.map_or(0, |player| self.count(state, player)),
        }
    }

    /// The player's count as a scoreboard cell, such as `Road 6`.
    fn cell(self, count: u32) -> String {
        match self {
            Award::LongestRoad => format!("Road {count}"),
            Award::LargestArmy => format!("Knights {count}"),
        }
    }

    /// The footer line naming the holder, or what it takes to claim the award.
    fn summary(self, standing: Standing, holder_colour: Option<&str>) -> String {
        match (standing.holder, holder_colour) {
            (Some(player), Some(colour)) => format!(
                "{} · Player {} · {} · {} · +{} pts",
                self.name(),
                player.index() + 1,
                colour,
                self.cell(standing.count),
                self.points()
            ),
            _ => format!(
                "{} · unclaimed · needs {}",
                self.name(),
                self.cell(self.minimum())
            ),
        }
    }

    fn column_x(self, columns_x: f32) -> f32 {
        match self {
            Award::LongestRoad => columns_x,
            Award::LargestArmy => columns_x + ROAD_COLUMN_WIDTH + COLUMN_GAP,
        }
    }

    fn column_width(self) -> f32 {
        match self {
            Award::LongestRoad => ROAD_COLUMN_WIDTH,
            Award::LargestArmy => KNIGHTS_COLUMN_WIDTH,
        }
    }
}

/// Draws `player`'s road length and knights played from `at`, the top left of the columns
/// in their row. A held award's cell becomes a gold badge.
pub(super) fn columns(screen: &mut Screen<'_>, state: &GameState, player: PlayerId, at: UiPoint) {
    for award in Award::ALL {
        let x = award.column_x(at.x);
        let width = award.column_width();
        let text = award.cell(award.count(state, player));
        if award.holder(state) == Some(player) {
            screen.panel(
                [x - BADGE_PADDING, at.y - 2.0, width, COLUMN_HEIGHT + 2.0],
                GOLD,
                radius::INSET,
            );
            screen.text([x, at.y, width, COLUMN_HEIGHT], text, BADGE);
        } else {
            screen.text([x, at.y, width, COLUMN_HEIGHT], text, COLUMN);
        }
    }
}

/// Draws one line per award from `at`, naming its holder and the points it adds.
pub(super) fn footer(screen: &mut Screen<'_>, state: &GameState, at: UiPoint, width: f32) {
    for (line, award) in Award::ALL.into_iter().enumerate() {
        let standing = award.standing(state);
        let colour = standing
            .holder
            .map(|player| colour_name(state.player(player).colour));
        let held = standing.holder.is_some();
        screen.text(
            [
                at.x,
                at.y + FOOTER_LINE_HEIGHT * line as f32,
                width,
                FOOTER_LINE_HEIGHT,
            ],
            award.summary(standing, colour),
            CAPTION.coloured(if held { INK } else { MUTED }),
        );
    }
}

#[cfg(test)]
mod tests;
