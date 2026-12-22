//! A row of buttons with one player colour each, for the setup and the online lobby.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use crate::rules::PlayerColour;

use super::super::screens::Screen;
use super::super::style::colour_swatch;

/// The side of a colour button, in HUD units.
pub(super) const COLOUR_SIDE: f32 = 34.0;
const COLOUR_STEP: f32 = 38.0;
const SWATCH_INSET: f32 = 9.0;
/// The opacity of a colour another player has.
const TAKEN_OPACITY: f32 = 0.3;

/// The colour buttons of one player.
pub(super) struct ColourRow<'a> {
    pub(super) chosen: PlayerColour,
    /// Whether the player can have the colour.
    pub(super) available: &'a dyn Fn(PlayerColour) -> bool,
    /// The id a colour's button takes clicks as.
    pub(super) id: &'a dyn Fn(PlayerColour) -> String,
}

impl ColourRow<'_> {
    /// Draws the buttons to the right of `at`, dimmed where the colour is taken.
    pub(super) fn draw(&self, screen: &mut Screen<'_>, at: UiPoint) {
        let side = COLOUR_SIDE - 2.0 * SWATCH_INSET;
        for (index, colour) in PlayerColour::ALL.into_iter().enumerate() {
            let left = at.x + COLOUR_STEP * index as f32;
            let available = (self.available)(colour);
            let id = (self.id)(colour);
            let tile = UiRect::from_min_size(
                UiPoint::new(left, at.y),
                UiSize::new(COLOUR_SIDE, COLOUR_SIDE),
            );
            screen.tile(tile, available.then_some(&id), self.chosen == colour);
            screen.panel(
                [left + SWATCH_INSET, at.y + SWATCH_INSET, side, side],
                colour_swatch(colour).with_alpha(if available { 1.0 } else { TAKEN_OPACITY }),
            );
        }
    }
}
