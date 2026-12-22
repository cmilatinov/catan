//! A row of buttons with one player color each, for the setup and the online lobby.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use crate::rules::PlayerColor;

use super::super::screens::Screen;
use super::super::style::color_swatch;

/// The side of a color button, in HUD units.
pub(super) const COLOR_SIDE: f32 = 34.0;
const COLOR_STEP: f32 = 38.0;
const SWATCH_INSET: f32 = 9.0;
/// The opacity of a color another player has.
const TAKEN_OPACITY: f32 = 0.3;

/// The color buttons of one player.
pub(super) struct ColorRow<'a> {
    pub(super) chosen: PlayerColor,
    /// Whether the player can have the color.
    pub(super) available: &'a dyn Fn(PlayerColor) -> bool,
    /// The id a color's button takes clicks as.
    pub(super) id: &'a dyn Fn(PlayerColor) -> String,
}

impl ColorRow<'_> {
    /// Draws the buttons to the right of `at`, dimmed where the color is taken.
    pub(super) fn draw(&self, screen: &mut Screen<'_>, at: UiPoint) {
        let side = COLOR_SIDE - 2.0 * SWATCH_INSET;
        for (index, color) in PlayerColor::ALL.into_iter().enumerate() {
            let left = at.x + COLOR_STEP * index as f32;
            let available = (self.available)(color);
            let id = (self.id)(color);
            let tile = UiRect::from_min_size(
                UiPoint::new(left, at.y),
                UiSize::new(COLOR_SIDE, COLOR_SIDE),
            );
            screen.tile(tile, available.then_some(&id), self.chosen == color);
            screen.panel(
                [left + SWATCH_INSET, at.y + SWATCH_INSET, side, side],
                color_swatch(color).with_alpha(if available { 1.0 } else { TAKEN_OPACITY }),
            );
        }
    }
}
