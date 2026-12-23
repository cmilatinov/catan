//! What the pointer rests on in the HUD, and the tooltip it brings up: a player's other
//! counts beside their scoreboard row, a build button's name, cost and pieces left to the
//! left of the button, or what the button of the [`roll_chart`] or of the hand's order does.

use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect, UiSize};

use crate::rules::{GameState, PlayerId, Resource, ResourceCounts};

use super::super::style::{LABEL, NOTE, TITLE};
use super::action_column::{self, ColumnItem};
use super::awards::Award;
use super::{color_name, hud_scale, roll_chart, scoreboard, turn, Align, HudPointer, Screen};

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
    /// The button of the rolls so far.
    Rolls,
    /// The button that sorts the hand.
    SortHand,
}

impl HudSpot {
    pub(in super::super) fn at(state: &GameState, pointer: &HudPointer) -> Option<Self> {
        scoreboard::row_at(pointer.viewport, state, pointer.at)
            .map(Self::Player)
            .or_else(|| action_column::item_at(pointer.viewport, pointer.at).map(Self::Item))
            .or_else(|| {
                let icon = roll_chart::icon_rect(pointer.viewport, state);
                icon.contains(pointer.at).then_some(Self::Rolls)
            })
            .or_else(|| {
                let sort = turn::sort_button_rect(pointer.viewport);
                sort.contains(pointer.at).then_some(Self::SortHand)
            })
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
            title: format!("{} ({})", player.name, color_name(player.color)),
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

    /// What a button without other counts does.
    fn action(title: &str, explanation: &str) -> Self {
        let line = TooltipLine {
            label: explanation.to_owned(),
            value: String::new(),
        };
        Self {
            title: title.to_owned(),
            lines: vec![line],
            cost: Vec::new(),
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

    /// The tooltip with its top left at `at`, as a full-viewport layer.
    fn draw(self, ui: &mut UiArena, viewport: UiRect, at: UiPoint) -> UiNodeHandle {
        let mut screen = Screen::new(ui, viewport, (at.x, at.y), hud_scale(viewport));
        // A long name widens the tooltip, the one place that shows all of it.
        let width = WIDTH.max(screen.text_width(&self.title, TITLE) + 2.0 * PADDING);
        screen.frame(width, self.height());
        let line = |index: usize| {
            let top = PADDING + LINE_HEIGHT * index as f32;
            [PADDING, top, width - 2.0 * PADDING, LINE_HEIGHT]
        };
        screen.text(line(0), self.title, TITLE);
        let costs_top = PADDING + LINE_HEIGHT * (1 + self.lines.len()) as f32 + GAP;
        for (index, text) in self.lines.into_iter().enumerate() {
            screen.text(line(index + 1), text.label, NOTE);
            screen.aligned_text(line(index + 1), text.value, LABEL, Align::Right);
        }
        for (index, resource) in self.cost.into_iter().enumerate() {
            let left = PADDING + (COST_ICON_SIZE + COST_GAP) * index as f32;
            let icon = UiRect::from_min_size(
                UiPoint::new(left, costs_top),
                UiSize::new(COST_ICON_SIZE, COST_ICON_SIZE),
            );
            screen.art(icon, resource_icon(resource));
        }
        screen.root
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

/// The size of a tooltip `height` HUD units high in `viewport`.
fn tooltip_size(viewport: UiRect, height: f32) -> UiSize {
    let scale = hud_scale(viewport);
    UiSize::new(WIDTH * scale, height * scale)
}

/// Where a tooltip `height` HUD units high goes for the scoreboard row of `player`: right
/// of it, level with its top.
fn beside_row(viewport: UiRect, state: &GameState, player: PlayerId, height: f32) -> UiRect {
    let row = scoreboard::player_row(viewport, state, player);
    right_of(viewport, row, height)
}

/// Where a tooltip `height` HUD units high goes to the right of `rect`, level with its top.
fn right_of(viewport: UiRect, rect: UiRect, height: f32) -> UiRect {
    let min = UiPoint::new(rect.max.x + GAP * hud_scale(viewport), rect.min.y);
    UiRect::from_min_size(min, tooltip_size(viewport, height))
}

/// Where a tooltip `height` HUD units high goes for the button that sorts the hand: left of
/// it, level with its bottom.
fn beside_sort(viewport: UiRect, height: f32) -> UiRect {
    let size = tooltip_size(viewport, height);
    let button = turn::sort_button_rect(viewport);
    let left = button.min.x - GAP * hud_scale(viewport) - size.width;
    UiRect::from_min_size(UiPoint::new(left, button.max.y - size.height), size)
}

/// Where a tooltip `height` HUD units high goes for the button of `item`: left of it,
/// level with its middle.
fn beside_button(viewport: UiRect, item: ColumnItem, height: f32) -> UiRect {
    let size = tooltip_size(viewport, height);
    let button = action_column::item_rect(viewport, item);
    let min = UiPoint::new(
        button.min.x - GAP * hud_scale(viewport) - size.width,
        (button.min.y + button.max.y - size.height) * 0.5,
    );
    UiRect::from_min_size(min, size)
}

/// The tooltip for `spot` on the screen of `player` as a full-viewport layer that
/// takes no pointer events.
pub(super) fn view(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    player: PlayerId,
    spot: HudSpot,
) -> UiNodeHandle {
    match spot {
        HudSpot::Player(shown) => {
            let tooltip = Tooltip::player(state, shown);
            let at = beside_row(viewport, state, shown, tooltip.height()).min;
            tooltip.draw(ui, viewport, at)
        }
        HudSpot::Item(item) => {
            let tooltip = Tooltip::item(state, player, item);
            let at = beside_button(viewport, item, tooltip.height()).min;
            tooltip.draw(ui, viewport, at)
        }
        HudSpot::Rolls => {
            let tooltip = Tooltip::action("Dice rolls", "Show or hide the chart");
            let icon = roll_chart::icon_rect(viewport, state);
            let at = right_of(viewport, icon, tooltip.height()).min;
            tooltip.draw(ui, viewport, at)
        }
        HudSpot::SortHand => {
            let tooltip = Tooltip::action("Sort hand", "Group cards of a kind");
            let at = beside_sort(viewport, tooltip.height()).min;
            tooltip.draw(ui, viewport, at)
        }
    }
}

#[cfg(test)]
mod tests;
