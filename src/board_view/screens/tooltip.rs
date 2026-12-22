//! What the pointer rests on in the HUD, and the tooltip it brings up: a player's other
//! counts beside their scoreboard row, or a build button's name, cost and pieces left to
//! the left of the button.

use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect, UiSize};

use crate::rules::{GameState, PlayerId, Resource, ResourceCounts};

use super::super::style::{LABEL, NOTE, TITLE};
use super::action_column::{self, ColumnItem};
use super::awards::Award;
use super::{colour_name, hud_scale, scoreboard, Align, HudPointer, Screen};

const WIDTH: f32 = 240.0;
const PADDING: f32 = 12.0;
const LINE_HEIGHT: f32 = 24.0;
/// The space between a tooltip and what it explains.
const GAP: f32 = 8.0;
const COST_ICON_SIZE: f32 = 24.0;
const COST_GAP: f32 = 4.0;

/// The part of the HUD under the pointer that has a tooltip.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) enum HudSpot {
    Player(PlayerId),
    Item(ColumnItem),
}

impl HudSpot {
    pub(in super::super) fn at(state: &GameState, pointer: &HudPointer) -> Option<Self> {
        scoreboard::row_at(pointer.viewport, state, pointer.at)
            .map(Self::Player)
            .or_else(|| action_column::item_at(pointer.viewport, pointer.at).map(Self::Item))
    }
}

/// A tooltip's text: a title, then lines with a value at the right, then a cost.
#[derive(Clone, Debug, PartialEq, Eq)]
struct Tooltip {
    title: String,
    lines: Vec<TooltipLine>,
    cost: Vec<Resource>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct TooltipLine {
    label: String,
    value: String,
}

impl Tooltip {
    fn of(state: &GameState, player: PlayerId, spot: HudSpot) -> Self {
        match spot {
            HudSpot::Player(shown) => Self::player(state, shown),
            HudSpot::Item(item) => Self::item(state, player, item),
        }
    }

    /// The counts the scoreboard row leaves out. Only how many development cards: which
    /// they are stays hidden from the other players.
    fn player(state: &GameState, id: PlayerId) -> Self {
        let player = state.player(id);
        let development = TooltipLine {
            label: "Development cards".to_owned(),
            value: state.development_cards(id).len().to_string(),
        };
        let awards = Award::ALL.into_iter().map(|award| TooltipLine {
            label: award.counted().to_owned(),
            value: award.standing(state, id),
        });
        Self {
            title: format!("{} · {}", player.name, colour_name(player.colour)),
            lines: std::iter::once(development).chain(awards).collect(),
            cost: Vec::new(),
        }
    }

    fn item(state: &GameState, player: PlayerId, item: ColumnItem) -> Self {
        let left = item.left(state, player).map(|left| TooltipLine {
            label: item.supply().to_owned(),
            value: left.to_string(),
        });
        let trade = (item == ColumnItem::Trade).then(|| TooltipLine {
            label: "With players or the bank".to_owned(),
            value: String::new(),
        });
        Self {
            title: item.name().to_owned(),
            lines: left.into_iter().chain(trade).collect(),
            cost: item
                .cost()
                .map(|cost| cost_cards(&cost))
                .unwrap_or_default(),
        }
    }

    /// The tooltip's height, in HUD units.
    fn height(&self) -> f32 {
        let cost = if self.cost.is_empty() {
            0.0
        } else {
            GAP + COST_ICON_SIZE
        };
        2.0 * PADDING + LINE_HEIGHT * (1 + self.lines.len()) as f32 + cost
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

/// Where a tooltip `height` HUD units high for `spot` goes in `viewport`: right of a
/// scoreboard row, level with its top, or left of a button, level with its middle.
fn tooltip_rect(viewport: UiRect, spot: HudSpot, height: f32) -> UiRect {
    let scale = hud_scale(viewport);
    let size = UiSize::new(WIDTH * scale, height * scale);
    let min = match spot {
        HudSpot::Player(player) => {
            let row = scoreboard::player_row(viewport, player);
            UiPoint::new(row.max.x + GAP * scale, row.min.y)
        }
        HudSpot::Item(item) => {
            let button = action_column::item_rect(viewport, item);
            UiPoint::new(
                button.min.x - GAP * scale - size.width,
                (button.min.y + button.max.y - size.height) * 0.5,
            )
        }
    };
    UiRect::from_min_size(min, size)
}

/// The tooltip for `spot` on the screen of `player` as a full-viewport layer that takes no pointer events.
pub(super) fn view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    player: PlayerId,
    spot: HudSpot,
) -> UiNodeHandle {
    let tooltip = Tooltip::of(state, player, spot);
    let height = tooltip.height();
    let at = tooltip_rect(viewport, spot, height).min;
    let mut screen = Screen::new(ui, viewport, (at.x, at.y), hud_scale(viewport));
    screen.frame(WIDTH, height);
    let line = |index: usize| {
        let top = PADDING + LINE_HEIGHT * index as f32;
        [PADDING, top, WIDTH - 2.0 * PADDING, LINE_HEIGHT]
    };
    screen.text(line(0), tooltip.title, TITLE);
    let costs_top = PADDING + LINE_HEIGHT * (1 + tooltip.lines.len()) as f32 + GAP;
    for (index, text) in tooltip.lines.into_iter().enumerate() {
        screen.text(line(index + 1), text.label, NOTE);
        screen.aligned_text(line(index + 1), text.value, LABEL, Align::Right);
    }
    for (index, resource) in tooltip.cost.into_iter().enumerate() {
        let left = PADDING + (COST_ICON_SIZE + COST_GAP) * index as f32;
        let icon = UiRect::from_min_size(
            UiPoint::new(left, costs_top),
            UiSize::new(COST_ICON_SIZE, COST_ICON_SIZE),
        );
        screen.art(icon, resource_icon(resource));
    }
    screen.root
}

#[cfg(test)]
mod tests;
