//! The HUD's colors and text styles, named by role. Every screen and dialog draws with
//! these and never with a size or color of its own; `docs/UI.md` has the rules.

use calyx_engine::ui::{UiColor, UiFont};

use crate::rules::PlayerColor;

/// The fill of every panel and dialog.
pub(super) const BACKGROUND: UiColor = UiColor::rgba(16, 26, 42, 255);
/// Body text on the background.
pub(super) const FOREGROUND: UiColor = UiColor::rgba(234, 241, 250, 255);
/// The accent: the main action, usable action icons, count badges, award marks and the name
/// of the player whose own screen it is.
pub(super) const PRIMARY: UiColor = UiColor::rgba(240, 190, 72, 255);
/// The main action under the pointer.
pub(super) const PRIMARY_HOVER: UiColor = UiColor::rgba(250, 210, 112, 255);
/// Text on the accent.
pub(super) const PRIMARY_FOREGROUND: UiColor = UiColor::rgba(24, 20, 8, 255);
/// An action that stands back from the main one.
pub(super) const SECONDARY: UiColor = UiColor::rgba(27, 37, 53, 255);
/// A secondary action under the pointer.
pub(super) const SECONDARY_HOVER: UiColor = UiColor::rgba(42, 54, 73, 255);
/// Text on a secondary action.
pub(super) const SECONDARY_FOREGROUND: UiColor = UiColor::rgba(166, 177, 192, 255);
/// A declining or deleting action under the pointer.
pub(super) const DESTRUCTIVE: UiColor = UiColor::rgba(190, 58, 52, 255);
/// Text on a destructive action under the pointer.
pub(super) const DESTRUCTIVE_FOREGROUND: UiColor = UiColor::rgba(255, 240, 238, 255);
/// A highlighted row, a chosen option, and an option under the pointer.
pub(super) const MUTED: UiColor = UiColor::rgba(34, 57, 90, 255);
/// Quiet text: notes, column headers and control hints.
pub(super) const MUTED_FOREGROUND: UiColor = UiColor::rgba(163, 180, 201, 255);
/// The label or icon of an action the player cannot take.
pub(super) const DISABLED_FOREGROUND: UiColor = UiColor::rgba(113, 131, 155, 255);
/// The thin border around a panel, an option or a card.
pub(super) const BORDER: UiColor = UiColor::rgba(74, 127, 184, 255);
/// The border around a secondary or disabled button.
pub(super) const BORDER_MUTED: UiColor = UiColor::rgba(56, 76, 102, 255);
/// The outline of what is chosen, or under the pointer.
pub(super) const RING: UiColor = PRIMARY;
/// The tint card art is drawn with: none, so the art keeps its own colors.
pub(super) const CARD_ART_TINT: UiColor = UiColor::rgba(255, 255, 255, 255);
/// The tint of a card in the hand that cannot be played this turn.
pub(super) const CARD_DIMMED_TINT: UiColor = UiColor::rgba(104, 112, 124, 255);
/// The frame color of the card art, drawn under it to fill its rounded corners.
pub(super) const CARD_FRAME: UiColor = UiColor::rgba(242, 227, 171, 255);
/// The outline around a card selected for a dialog.
pub(super) const CARD_SELECTED: UiColor = RING;
/// The width of a selected card's outline, drawn just outside the card.
pub(super) const CARD_SELECTED_WIDTH: f32 = 5.0;
/// The outline of a resource row card under the pointer.
pub(super) const CARD_HOVER_EDGE: UiColor = RING;
/// The veil over a resource row card that takes no clicks.
pub(super) const CARD_VEIL: UiColor = UiColor::rgba(16, 26, 42, 165);

/// A bar of a chart. The one bar that matters now takes [`PRIMARY`].
pub(super) const CHART_BAR: UiColor = UiColor::rgba(74, 127, 184, 255);
/// The bar behind a chart's bar that shows the count to expect.
pub(super) const CHART_EXPECTED: UiColor = UiColor::rgba(42, 60, 86, 255);

/// The veil over the game while it is paused.
pub(super) const PAUSE_VEIL: UiColor = UiColor::rgba(16, 26, 42, 110);

/// The width of a panel's, button's and card's border.
pub(super) const BORDER_WIDTH: f32 = 1.0;
/// The width of the border around the build button of the piece being placed.
pub(super) const SELECTED_BORDER_WIDTH: f32 = 2.0;

/// A size and color for a line of HUD text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TextStyle {
    pub(super) font: UiFont,
    pub(super) size: f32,
    pub(super) color: UiColor,
}

impl TextStyle {
    const fn new(font: UiFont, size: f32, color: UiColor) -> Self {
        Self { font, size, color }
    }

    /// The same size in another color, for text whose color carries a state.
    pub(super) const fn colored(self, color: UiColor) -> Self {
        Self { color, ..self }
    }
}

/// The win screen's headline.
pub(super) const DISPLAY: TextStyle = TextStyle::new(UiFont::Bold, 24.0, FOREGROUND);
/// A dialog, screen or tooltip title.
pub(super) const TITLE: TextStyle = TextStyle::new(UiFont::Bold, 18.0, FOREGROUND);
/// A name, a count or a button's label.
pub(super) const LABEL: TextStyle = TextStyle::new(UiFont::Medium, 16.0, FOREGROUND);
/// An explanation, a dialog's status line or a secondary count.
pub(super) const NOTE: TextStyle = TextStyle::new(UiFont::Regular, 16.0, MUTED_FOREGROUND);
/// Small print: column headers and the captions under cards.
pub(super) const CAPTION: TextStyle = TextStyle::new(UiFont::Regular, 14.0, MUTED_FOREGROUND);
/// The name of a player in small print, in their color.
pub(super) const CAPTION_NAME: TextStyle = TextStyle::new(UiFont::Medium, 14.0, FOREGROUND);
/// What a mouse button does, beside its icon.
pub(super) const HINT: TextStyle = TextStyle::new(UiFont::Regular, 12.0, MUTED_FOREGROUND);
/// The count on a badge.
pub(super) const BADGE: TextStyle = TextStyle::new(UiFont::Bold, 14.0, PRIMARY_FOREGROUND);

/// The swatch color of a player color.
pub(super) fn color_swatch(color: PlayerColor) -> UiColor {
    match color {
        PlayerColor::Red => UiColor::rgba(224, 88, 78, 255),
        PlayerColor::Blue => UiColor::rgba(76, 143, 232, 255),
        PlayerColor::Green => UiColor::rgba(77, 179, 106, 255),
        PlayerColor::Orange => UiColor::rgba(240, 147, 62, 255),
        PlayerColor::Purple => UiColor::rgba(176, 124, 232, 255),
    }
}
