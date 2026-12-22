//! The HUD's one look: navy panels with hard corners and thin blue borders, and the text
//! styles every screen and dialog draws with. Screens pick a named style here rather than
//! a size or colour of their own.

use calyx_engine::ui::UiColor;

use crate::rules::PlayerColour;

/// Body text on a panel.
pub(super) const INK: UiColor = UiColor::rgba(234, 241, 250, 255);
/// Secondary text: notes and column headers.
pub(super) const MUTED: UiColor = UiColor::rgba(163, 180, 201, 255);
/// The label or icon of an action the player cannot take.
pub(super) const DISABLED: UiColor = UiColor::rgba(113, 131, 155, 255);
/// The accent: the phase button, chosen buttons, count badges and award marks.
pub(super) const ACCENT: UiColor = UiColor::rgba(91, 155, 224, 255);
/// An accent button under the pointer.
pub(super) const ACCENT_HOVER: UiColor = UiColor::rgba(125, 178, 236, 255);
/// Text on the accent colour.
pub(super) const ON_ACCENT: UiColor = UiColor::rgba(11, 20, 32, 255);
/// The fill of every panel, dialog and button.
pub(super) const PANEL: UiColor = UiColor::rgba(16, 26, 42, 255);
/// The thin border around a panel, button or card.
pub(super) const EDGE: UiColor = UiColor::rgba(74, 127, 184, 255);
/// The border around a button that takes no clicks.
pub(super) const EDGE_DISABLED: UiColor = UiColor::rgba(54, 86, 122, 255);
/// A highlighted row, and a button under the pointer.
pub(super) const RAISED: UiColor = UiColor::rgba(34, 57, 90, 255);
/// The tint card art is drawn with: none, so the art keeps its own colours.
pub(super) const CARD_ART_TINT: UiColor = UiColor::rgba(255, 255, 255, 255);
/// The tint of a card in the hand that cannot be played this turn.
pub(super) const CARD_DIMMED_TINT: UiColor = UiColor::rgba(104, 112, 124, 255);
/// The frame colour of the card art, drawn under it to fill its rounded corners.
pub(super) const CARD_FRAME: UiColor = UiColor::rgba(242, 227, 171, 255);
/// The outline around a card selected for a dialog.
pub(super) const CARD_SELECTED: UiColor = ACCENT;
/// The width of a selected card's outline, drawn just outside the card.
pub(super) const CARD_SELECTED_WIDTH: f32 = 5.0;
/// The outline of a resource row card under the pointer.
pub(super) const CARD_HOVER_EDGE: UiColor = INK;
/// The veil over a resource row card that takes no clicks.
pub(super) const CARD_VEIL: UiColor = UiColor::rgba(16, 26, 42, 165);

/// The veil over the game while it is paused.
pub(super) const PAUSE_VEIL: UiColor = UiColor::rgba(16, 26, 42, 110);

/// The width of a panel's, button's and card's border.
pub(super) const EDGE_WIDTH: f32 = 1.0;
/// The width of the border around the build button of the piece being placed.
pub(super) const SELECTED_EDGE_WIDTH: f32 = 2.0;

/// A size and colour for a line of HUD text.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct TextStyle {
    pub(super) size: f32,
    pub(super) colour: UiColor,
}

impl TextStyle {
    const fn new(size: f32, colour: UiColor) -> Self {
        Self { size, colour }
    }

    /// The same size in another colour, for text whose colour carries a state.
    pub(super) const fn coloured(self, colour: UiColor) -> Self {
        Self { colour, ..self }
    }
}

/// The win screen's headline.
pub(super) const DISPLAY: TextStyle = TextStyle::new(24.0, INK);
/// A dialog, screen or tooltip title.
pub(super) const TITLE: TextStyle = TextStyle::new(18.0, INK);
/// A name, a count or a button's label.
pub(super) const LABEL: TextStyle = TextStyle::new(16.0, INK);
/// An explanation, a dialog's status line or a secondary count.
pub(super) const NOTE: TextStyle = TextStyle::new(16.0, MUTED);
/// Small print: column headers and the captions under cards.
pub(super) const CAPTION: TextStyle = TextStyle::new(14.0, MUTED);
/// The count on a badge.
pub(super) const BADGE: TextStyle = TextStyle::new(14.0, ON_ACCENT);

/// The swatch colour of a player colour.
pub(super) fn colour_swatch(colour: PlayerColour) -> UiColor {
    match colour {
        PlayerColour::Red => UiColor::rgba(224, 88, 78, 255),
        PlayerColour::Blue => UiColor::rgba(76, 143, 232, 255),
        PlayerColour::Green => UiColor::rgba(77, 179, 106, 255),
        PlayerColour::Orange => UiColor::rgba(240, 147, 62, 255),
        PlayerColour::Purple => UiColor::rgba(176, 124, 232, 255),
    }
}
