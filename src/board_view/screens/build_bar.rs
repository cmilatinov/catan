//! The build bar: road, settlement, city and development card tiles in the active
//! player's colour, each with its cost in resource icons and how many are left. A tile the
//! player cannot take now is dimmed and takes no clicks. A piece starts its placement and
//! the development card buys one.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use crate::rules::game::{CITY_COST, DEVELOPMENT_COST, ROAD_COST, SETTLEMENT_COST};
use crate::rules::{Action, GameState, PlayerColour, Resource, ResourceCounts};

use super::super::pieces::Placement;
use super::super::style::{CELL, COLUMN, DIMMED, LABEL_DISABLED};
use super::{colour_name, Screen};

const BUILD_ROAD: &str = "catan-build-road";
const BUILD_SETTLEMENT: &str = "catan-build-settlement";
const BUILD_CITY: &str = "catan-build-city";
const BUY_DEVELOPMENT: &str = "catan-buy-development";

const TILE_WIDTH: f32 = 126.0;
const TILE_GAP: f32 = 8.0;
const TILE_HEIGHT: f32 = 112.0;
/// The tile's name and count line.
const LINE_TOP: f32 = 6.0;
const LINE_HEIGHT: f32 = 20.0;
const LINE_INSET: f32 = 9.0;
const COUNT_WIDTH: f32 = 34.0;
const ICON_SIZE: f32 = 46.0;
const ICON_TOP: f32 = 28.0;
const COST_ICON_SIZE: f32 = 22.0;
const COST_GAP: f32 = 2.0;
const COST_TOP: f32 = 82.0;

/// The bar's width and height in panel units.
pub(super) const WIDTH: f32 = 4.0 * TILE_WIDTH + 3.0 * TILE_GAP;
pub(super) const HEIGHT: f32 = TILE_HEIGHT;

/// What a tile of the build bar offers.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum BarItem {
    Piece(Placement),
    DevelopmentCard,
}

impl BarItem {
    /// The tiles from left to right.
    pub(super) const ALL: [BarItem; 4] = [
        BarItem::Piece(Placement::Road),
        BarItem::Piece(Placement::Settlement),
        BarItem::Piece(Placement::City),
        BarItem::DevelopmentCard,
    ];

    /// The HUD id the tile takes clicks as.
    pub(super) fn id(self) -> &'static str {
        match self {
            BarItem::Piece(Placement::Road) => BUILD_ROAD,
            BarItem::Piece(Placement::Settlement) => BUILD_SETTLEMENT,
            BarItem::Piece(Placement::City) => BUILD_CITY,
            BarItem::DevelopmentCard => BUY_DEVELOPMENT,
        }
    }

    fn name(self) -> &'static str {
        match self {
            BarItem::Piece(Placement::Road) => "Road",
            BarItem::Piece(Placement::Settlement) => "Settlement",
            BarItem::Piece(Placement::City) => "City",
            BarItem::DevelopmentCard => "Card",
        }
    }

    fn cost(self) -> ResourceCounts {
        match self {
            BarItem::Piece(Placement::Road) => ROAD_COST,
            BarItem::Piece(Placement::Settlement) => SETTLEMENT_COST,
            BarItem::Piece(Placement::City) => CITY_COST,
            BarItem::DevelopmentCard => DEVELOPMENT_COST,
        }
    }

    /// The icon's texture key: a piece in `colour`, or the development card's back.
    fn icon(self, colour: PlayerColour) -> String {
        let colour = colour_name(colour).to_lowercase();
        match self {
            BarItem::Piece(Placement::Road) => format!("icons/road_{colour}"),
            BarItem::Piece(Placement::Settlement) => format!("icons/settlement_{colour}"),
            BarItem::Piece(Placement::City) => format!("icons/city_{colour}"),
            BarItem::DevelopmentCard => "icons/development_card".to_owned(),
        }
    }

    /// How many are left to take: pieces in the active player's supply, or cards in the
    /// deck.
    fn left(self, state: &GameState) -> u32 {
        let pieces = state.player(state.active_player()).pieces;
        match self {
            BarItem::Piece(Placement::Road) => pieces.roads,
            BarItem::Piece(Placement::Settlement) => pieces.settlements,
            BarItem::Piece(Placement::City) => pieces.cities,
            BarItem::DevelopmentCard => {
                u32::try_from(state.development_cards_remaining()).expect("a deck of 25 cards")
            }
        }
    }

    /// Whether the active player can take one now: build the piece somewhere, or buy a
    /// card. That needs the cost in hand and one left.
    pub(super) fn available(self, state: &GameState) -> bool {
        match self {
            BarItem::Piece(placement) => placement.can_build(state),
            BarItem::DevelopmentCard => state
                .check(&Action::buy_development_card(state.active_player()))
                .is_ok(),
        }
    }
}

/// The resources of `cost`, one per card, in [`Resource::ALL`] order.
fn cost_cards(cost: &ResourceCounts) -> Vec<Resource> {
    Resource::ALL
        .into_iter()
        .flat_map(|resource| (0..cost.get(resource)).map(move |_| resource))
        .collect()
}

fn resource_icon(resource: Resource) -> &'static str {
    match resource {
        Resource::Wood => "icons/resource_wood",
        Resource::Wheat => "icons/resource_wheat",
        Resource::Sheep => "icons/resource_sheep",
        Resource::Brick => "icons/resource_brick",
        Resource::Stone => "icons/resource_stone",
    }
}

/// The tile at `index` of a bar whose top left is `origin`.
fn tile_rect(origin: UiPoint, index: usize) -> UiRect {
    let x = origin.x + (TILE_WIDTH + TILE_GAP) * index as f32;
    UiRect::from_min_size(
        UiPoint::new(x, origin.y),
        UiSize::new(TILE_WIDTH, TILE_HEIGHT),
    )
}

/// The bar with its top left at `origin`, with the piece being placed, `build`, edged in
/// gold.
pub(super) fn bar(
    screen: &mut Screen<'_>,
    state: &GameState,
    build: Option<Placement>,
    origin: UiPoint,
) {
    for (index, item) in BarItem::ALL.into_iter().enumerate() {
        let selected = build.is_some_and(|placement| item == BarItem::Piece(placement));
        tile(screen, state, item, tile_rect(origin, index), selected);
    }
}

fn tile(screen: &mut Screen<'_>, state: &GameState, item: BarItem, rect: UiRect, selected: bool) {
    let available = item.available(state);
    screen.tile(rect, available.then_some(item.id()), selected);
    let opacity = if available { 1.0 } else { DIMMED };
    let name = if available {
        CELL
    } else {
        CELL.coloured(LABEL_DISABLED)
    };
    let line_y = rect.min.y + LINE_TOP;
    screen.text(
        [
            rect.min.x + LINE_INSET,
            line_y,
            TILE_WIDTH - COUNT_WIDTH - LINE_INSET,
            LINE_HEIGHT,
        ],
        item.name(),
        name,
    );
    screen.text(
        [rect.max.x - COUNT_WIDTH, line_y, COUNT_WIDTH, LINE_HEIGHT],
        format!("×{}", item.left(state)),
        COLUMN,
    );
    let colour = state.player(state.active_player()).colour;
    let icon = UiRect::from_min_size(
        UiPoint::new(
            rect.min.x + (TILE_WIDTH - ICON_SIZE) * 0.5,
            rect.min.y + ICON_TOP,
        ),
        UiSize::new(ICON_SIZE, ICON_SIZE),
    );
    screen.image(icon, &item.icon(colour), opacity);
    cost(screen, &item.cost(), rect, opacity);
}

/// The cost as a centred row of resource icons along the bottom of the tile at `rect`.
fn cost(screen: &mut Screen<'_>, cost: &ResourceCounts, rect: UiRect, opacity: f32) {
    let cards = cost_cards(cost);
    let width = cards.len() as f32 * (COST_ICON_SIZE + COST_GAP) - COST_GAP;
    let left = rect.min.x + (TILE_WIDTH - width) * 0.5;
    for (index, resource) in cards.into_iter().enumerate() {
        let x = left + (COST_ICON_SIZE + COST_GAP) * index as f32;
        let icon = UiRect::from_min_size(
            UiPoint::new(x, rect.min.y + COST_TOP),
            UiSize::new(COST_ICON_SIZE, COST_ICON_SIZE),
        );
        screen.image(icon, resource_icon(resource), opacity);
    }
}

#[cfg(test)]
mod tests;
