//! The HUD's one look: dark translucent panels edged in gold, the text styles and the
//! corner radii every screen and dialog draws with. Screens pick a named style here
//! rather than a size or colour of their own.

use calyx_engine::ui::UiColor;

use crate::rules::{DevelopmentCard, PlayerColour};

/// Body text on a panel.
pub(super) const INK: UiColor = UiColor::rgba(246, 239, 219, 255);
/// Secondary text: notes, column headers and disabled labels.
pub(super) const MUTED: UiColor = UiColor::rgba(184, 178, 160, 255);
/// The accent: selected buttons, highlights, award badges and panel edges.
pub(super) const GOLD: UiColor = UiColor::rgba(232, 186, 92, 255);
/// Text on gold and on card faces.
pub(super) const DARK: UiColor = UiColor::rgba(41, 32, 18, 255);
/// The dark translucent fill of every panel and dialog, which lets the board show through.
pub(super) const PANEL: UiColor = UiColor::rgba(20, 18, 14, 236);
/// The gold edge around a panel.
pub(super) const PANEL_EDGE: UiColor = UiColor::rgba(232, 186, 92, 120);
/// A button, field or highlighted row on a panel.
pub(super) const CONTROL: UiColor = UiColor::rgba(60, 54, 41, 235);
/// A button under the pointer.
pub(super) const CONTROL_HOVER: UiColor = UiColor::rgba(82, 72, 52, 245);
/// The quiet gold edge of an enabled button.
pub(super) const CONTROL_EDGE: UiColor = UiColor::rgba(232, 186, 92, 70);
/// The cream frame of a card.
pub(super) const CARD_FRAME: UiColor = UiColor::rgba(240, 229, 196, 255);
/// The tint card art is drawn with: none, so the art keeps its own colours.
pub(super) const CARD_ART_TINT: UiColor = UiColor::rgba(255, 255, 255, 255);
/// The glowing outline around a card selected for a dialog: brighter and warmer than the
/// gold of the card frames, so it stands out against them.
pub(super) const CARD_SELECTED: UiColor = UiColor::rgba(255, 196, 36, 255);
/// The width of a selected card's outline, drawn just outside the card.
pub(super) const CARD_SELECTED_WIDTH: f32 = 6.0;
/// The outline of a resource row card under the pointer.
pub(super) const CARD_HOVER_EDGE: UiColor = UiColor::rgba(246, 239, 219, 200);
/// The badge that counts a resource row card.
pub(super) const CARD_BADGE: UiColor = GOLD;
/// The veil over a resource row card that takes no clicks.
pub(super) const CARD_VEIL: UiColor = UiColor::rgba(20, 18, 14, 150);
/// The tint HUD icons are drawn with: none, like card art.
pub(super) const ICON_TINT: UiColor = CARD_ART_TINT;
/// The face of a rolled die.
pub(super) const DIE_FACE: UiColor = INK;
/// A die before the roll.
pub(super) const DIE_BLANK: UiColor = UiColor::rgba(60, 54, 41, 150);
/// A disabled button.
pub(super) const CONTROL_DISABLED: UiColor = UiColor::rgba(60, 54, 41, 106);
/// The label of a disabled button.
pub(super) const LABEL_DISABLED: UiColor = UiColor::rgba(184, 178, 160, 140);

/// The width of a panel's gold edge and of a button's edge.
pub(super) const EDGE_WIDTH: f32 = 1.0;
/// The height of the gold accent bar along a panel's top edge.
pub(super) const ACCENT_HEIGHT: f32 = 3.0;
/// The padding inside a button.
pub(super) const BUTTON_PADDING: f32 = 8.0;
/// The label size of a button.
pub(super) const BUTTON_TEXT_SIZE: f32 = 15.0;
/// The label size of the phase button, the turn's one large call to action.
pub(super) const PHASE_TEXT_SIZE: f32 = 22.0;
/// The width of the gold edge around the build bar piece being placed.
pub(super) const SELECTED_EDGE_WIDTH: f32 = 2.0;
/// The opacity of the icons on a build bar piece the player cannot take.
pub(super) const DIMMED: f32 = 0.3;

/// Corner radii, from the largest panel down to a die pip.
pub(super) mod radius {
    /// Panels and dialogs.
    pub(in super::super) const PANEL: f32 = 14.0;
    /// Cards and dice.
    pub(in super::super) const CARD: f32 = 8.0;
    /// Buttons and highlighted rows.
    pub(in super::super) const CONTROL: f32 = 7.0;
    /// A card's illustration area and an award badge.
    pub(in super::super) const INSET: f32 = 5.0;
    /// A player colour swatch.
    pub(in super::super) const SWATCH: f32 = 4.0;
    /// Die pips, accent bars and colour cues.
    pub(in super::super) const PIP: f32 = 3.0;
}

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
pub(super) const DISPLAY: TextStyle = TextStyle::new(28.0, INK);
/// A dialog or screen title.
pub(super) const TITLE: TextStyle = TextStyle::new(24.0, INK);
/// A panel heading, such as the scoreboard's.
pub(super) const HEADING: TextStyle = TextStyle::new(19.0, INK);
/// The line under a headline.
pub(super) const SUBTITLE: TextStyle = TextStyle::new(18.0, MUTED);
/// A player's name on a panel.
pub(super) const LABEL: TextStyle = TextStyle::new(17.0, INK);
/// A row's name, such as a resource in a dialog.
pub(super) const BODY: TextStyle = TextStyle::new(16.0, INK);
/// An explanation under a title.
pub(super) const NOTE: TextStyle = TextStyle::new(16.0, MUTED);
/// A note that calls for attention.
pub(super) const HIGHLIGHT: TextStyle = TextStyle::new(16.0, GOLD);
/// A dialog's status line, such as why a trade is not allowed.
pub(super) const STATUS: TextStyle = TextStyle::new(15.0, MUTED);
/// A dialog's result line, such as a completed trade.
pub(super) const MESSAGE: TextStyle = TextStyle::new(15.0, INK);
/// A table cell, such as a count on the scoreboard.
pub(super) const CELL: TextStyle = TextStyle::new(14.0, INK);
/// A column header or secondary cell.
pub(super) const COLUMN: TextStyle = TextStyle::new(14.0, MUTED);
/// Text on a gold badge.
pub(super) const BADGE: TextStyle = TextStyle::new(14.0, DARK);
/// Small print, such as an award footer line.
pub(super) const CAPTION: TextStyle = TextStyle::new(13.0, MUTED);
/// The count on a card face.
pub(super) const CARD_COUNT: TextStyle = TextStyle::new(30.0, DARK);
/// The name on a card face.
pub(super) const CARD_NAME: TextStyle = TextStyle::new(14.0, DARK);
/// Small print on a card face.
pub(super) const CARD_NOTE: TextStyle = TextStyle::new(13.0, UiColor::rgba(41, 32, 18, 178));

/// The swatch colour of a player colour.
pub(super) fn colour_swatch(colour: PlayerColour) -> UiColor {
    match colour {
        PlayerColour::Red => UiColor::rgba(241, 95, 86, 255),
        PlayerColour::Blue => UiColor::rgba(99, 162, 249, 255),
        PlayerColour::Green => UiColor::rgba(140, 211, 111, 255),
        PlayerColour::Orange => UiColor::rgba(247, 154, 69, 255),
        PlayerColour::Purple => UiColor::rgba(192, 137, 245, 255),
    }
}

/// The illustration colour of a development card.
pub(super) fn card_colour(card: DevelopmentCard) -> UiColor {
    match card {
        DevelopmentCard::Knight => UiColor::rgba(196, 92, 80, 255),
        DevelopmentCard::VictoryPoint => UiColor::rgba(236, 190, 84, 255),
        DevelopmentCard::RoadBuilding => UiColor::rgba(178, 128, 86, 255),
        DevelopmentCard::YearOfPlenty => UiColor::rgba(140, 196, 106, 255),
        DevelopmentCard::Monopoly => UiColor::rgba(160, 128, 206, 255),
    }
}
