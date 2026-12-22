//! The column of icon buttons at the middle of the right edge: road, settlement, city,
//! development card and trade. A button the player cannot use now is dimmed and takes no
//! clicks. A piece starts its placement, the development card buys one and trade opens the
//! trade dialog. Costs and counts show while the pointer is on a button; see
//! [`super::tooltip`].

use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect, UiSize};

use crate::rules::game::{CITY_COST, DEVELOPMENT_COST, ROAD_COST, SETTLEMENT_COST};
use crate::rules::{Action, GameState, Phase, PlayerId, ResourceCounts};

use super::super::pieces::Placement;
use super::super::player_trade::TRADE_OPEN;
use super::super::style::{DISABLED_FOREGROUND, PRIMARY};
use super::{hud_scale, scaled, Screen, MARGIN};

const BUILD_ROAD: &str = "catan-build-road";
const BUILD_SETTLEMENT: &str = "catan-build-settlement";
const BUILD_CITY: &str = "catan-build-city";
const BUY_DEVELOPMENT: &str = "catan-buy-development";

const BUTTON_SIZE: f32 = 48.0;
const GAP: f32 = 6.0;
const ICON_SIZE: f32 = 24.0;
/// The column's height, in HUD units.
const HEIGHT: f32 =
    ColumnItem::ALL.len() as f32 * BUTTON_SIZE + (ColumnItem::ALL.len() - 1) as f32 * GAP;

/// What a button of the column offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum ColumnItem {
    Piece(Placement),
    DevelopmentCard,
    Trade,
}

impl ColumnItem {
    /// The buttons from top to bottom.
    pub(super) const ALL: [ColumnItem; 5] = [
        ColumnItem::Piece(Placement::Road),
        ColumnItem::Piece(Placement::Settlement),
        ColumnItem::Piece(Placement::City),
        ColumnItem::DevelopmentCard,
        ColumnItem::Trade,
    ];

    /// The HUD id the button takes clicks as.
    pub(super) fn id(self) -> &'static str {
        match self {
            ColumnItem::Piece(Placement::Road) => BUILD_ROAD,
            ColumnItem::Piece(Placement::Settlement) => BUILD_SETTLEMENT,
            ColumnItem::Piece(Placement::City) => BUILD_CITY,
            ColumnItem::DevelopmentCard => BUY_DEVELOPMENT,
            ColumnItem::Trade => TRADE_OPEN,
        }
    }

    pub(super) fn name(self) -> &'static str {
        match self {
            ColumnItem::Piece(Placement::Road) => "Road",
            ColumnItem::Piece(Placement::Settlement) => "Settlement",
            ColumnItem::Piece(Placement::City) => "City",
            ColumnItem::DevelopmentCard => "Development card",
            ColumnItem::Trade => "Trade",
        }
    }

    /// What one costs, for the buttons that buy something.
    pub(super) fn cost(self) -> Option<ResourceCounts> {
        match self {
            ColumnItem::Piece(Placement::Road) => Some(ROAD_COST),
            ColumnItem::Piece(Placement::Settlement) => Some(SETTLEMENT_COST),
            ColumnItem::Piece(Placement::City) => Some(CITY_COST),
            ColumnItem::DevelopmentCard => Some(DEVELOPMENT_COST),
            ColumnItem::Trade => None,
        }
    }

    /// The icon's texture key.
    fn icon(self) -> &'static str {
        match self {
            ColumnItem::Piece(Placement::Road) => "icons/action_road",
            ColumnItem::Piece(Placement::Settlement) => "icons/action_settlement",
            ColumnItem::Piece(Placement::City) => "icons/action_city",
            ColumnItem::DevelopmentCard => "icons/action_development_card",
            ColumnItem::Trade => "icons/action_trade",
        }
    }

    /// How many are left to take: pieces in `player`'s supply, or cards in the
    /// deck.
    pub(super) fn left(self, state: &GameState, player: PlayerId) -> Option<u32> {
        let pieces = state.player(player).pieces;
        match self {
            ColumnItem::Piece(Placement::Road) => Some(pieces.roads),
            ColumnItem::Piece(Placement::Settlement) => Some(pieces.settlements),
            ColumnItem::Piece(Placement::City) => Some(pieces.cities),
            ColumnItem::DevelopmentCard => u32::try_from(state.development_cards_remaining()).ok(),
            ColumnItem::Trade => None,
        }
    }

    /// What [`Self::left`] counts.
    pub(super) fn supply(self) -> &'static str {
        match self {
            ColumnItem::DevelopmentCard => "Cards left",
            ColumnItem::Piece(_) | ColumnItem::Trade => "Pieces left",
        }
    }

    /// Whether the active player can use the button now: build the piece somewhere, buy a
    /// card or trade. Building and buying need the cost in hand and one left.
    pub(super) fn available(self, state: &GameState) -> bool {
        match self {
            ColumnItem::Piece(placement) => placement.can_build(state),
            ColumnItem::DevelopmentCard => state
                .check(&Action::buy_development_card(state.active_player()))
                .is_ok(),
            ColumnItem::Trade => state.phase() == Phase::Main,
        }
    }
}

/// The button at `index`, relative to the column, in HUD units.
fn button_rect(index: usize) -> UiRect {
    let top = (BUTTON_SIZE + GAP) * index as f32;
    let size = UiSize::new(BUTTON_SIZE, BUTTON_SIZE);
    UiRect::from_min_size(UiPoint::new(0.0, top), size)
}

/// The column's top left in `viewport`, in HUD units.
fn origin(viewport: UiRect) -> UiPoint {
    let scale = hud_scale(viewport);
    UiPoint::new(
        viewport.width() / scale - MARGIN - BUTTON_SIZE,
        (viewport.height() / scale - HEIGHT) * 0.5,
    )
}

/// Where the button of `item` is in `viewport`.
pub(super) fn item_rect(viewport: UiRect, item: ColumnItem) -> UiRect {
    let index = ColumnItem::ALL
        .into_iter()
        .position(|other| other == item)
        .unwrap_or_default();
    let (origin, rect) = (origin(viewport), button_rect(index));
    let moved = UiRect::from_min_size(
        UiPoint::new(origin.x + rect.min.x, origin.y + rect.min.y),
        rect.size(),
    );
    scaled(moved, hud_scale(viewport))
}

/// The button under `point`, whether or not it takes clicks.
pub(super) fn item_at(viewport: UiRect, point: UiPoint) -> Option<ColumnItem> {
    ColumnItem::ALL
        .into_iter()
        .find(|&item| item_rect(viewport, item).contains(point))
}

/// The column with the piece being placed, `build`, outlined. Without `enabled`, as while
/// a dialog is open, every button is dimmed.
pub(super) fn column(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    build: Option<Placement>,
    enabled: bool,
) -> UiNodeHandle {
    let scale = hud_scale(viewport);
    let origin = origin(viewport);
    let mut screen = Screen::new(ui, viewport, (origin.x * scale, origin.y * scale), scale);
    for (index, item) in ColumnItem::ALL.into_iter().enumerate() {
        let selected = build.is_some_and(|placement| item == ColumnItem::Piece(placement));
        let available = enabled && item.available(state);
        let rect = button_rect(index);
        screen.tile(rect, available.then_some(item.id()), selected);
        let inset = (BUTTON_SIZE - ICON_SIZE) * 0.5;
        let icon = UiRect::from_min_size(
            UiPoint::new(rect.min.x + inset, rect.min.y + inset),
            UiSize::new(ICON_SIZE, ICON_SIZE),
        );
        screen.image(
            icon,
            item.icon(),
            if available {
                PRIMARY
            } else {
                DISABLED_FOREGROUND
            },
        );
    }
    screen.root
}

#[cfg(test)]
mod tests;
