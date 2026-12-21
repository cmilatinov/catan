//! A row of the five resource cards drawn with their art, for dialogs that ask for a
//! resource: each card is a HUD button that reports its clicks, and the row can show a
//! count on each card.

use calyx_engine::input::Input;
use calyx_engine::ui::{
    Border, CornerRadius, PointerEvents, StylePatch, UiColor, UiPoint, UiRect, UiSize,
};

use crate::rules::{Resource, ResourceCounts};

use super::super::hand::CARD_ASPECT;
use super::super::style::{
    radius, BADGE, CARD_ART_TINT, CARD_BADGE, CARD_HOVER_EDGE, CARD_VEIL, EDGE_WIDTH,
};
use super::hand_view::{art_rect, resource_art};
use super::Screen;

/// The space between two cards of the row, in dialog units.
const GAP: f32 = 10.0;
/// The count badge's side, in dialog units.
const BADGE_SIZE: f32 = 26.0;

/// One resource row of a dialog. Its name keeps its cards' ids apart from another row's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in super::super) struct ResourceRow {
    pub(in super::super) name: &'static str,
}

/// What a resource row shows on its cards.
pub(in super::super) struct RowCards<'a> {
    /// The count on each card, such as how many of it are picked. A card counting zero
    /// shows no badge, and `None` shows no counts at all.
    pub(in super::super) counts: Option<ResourceCounts>,
    /// Whether a card takes clicks; one that does not is veiled.
    pub(in super::super) takes: &'a dyn Fn(Resource) -> bool,
}

impl ResourceRow {
    /// The HUD id of `resource`'s card.
    pub(in super::super) fn card_id(self, resource: Resource) -> String {
        format!("catan-{}-{resource:?}", self.name)
    }

    /// The resource whose card was clicked in the last HUD frame, if any.
    pub(in super::super) fn clicked(self, input: &Input) -> Option<Resource> {
        Resource::ALL
            .into_iter()
            .find(|&resource| input.hud_clicked(&self.card_id(resource)))
    }

    /// The HUD id of the count badge on `resource`'s card, in a row whose badges take
    /// clicks.
    pub(in super::super) fn badge_id(self, resource: Resource) -> String {
        format!("catan-{}-{resource:?}-badge", self.name)
    }

    /// Where `resource`'s card sits in a row drawn at `at` with cards `card_width` wide,
    /// in dialog units.
    pub(in super::super) fn card_rect(at: UiPoint, card_width: f32, resource: Resource) -> UiRect {
        let slot = Resource::ALL
            .into_iter()
            .position(|other| other == resource)
            .unwrap_or_default();
        slot_rect(at, card_width, slot)
    }

    /// The row's width in dialog units, with cards `card_width` wide.
    pub(in super::super) fn width(card_width: f32) -> f32 {
        let cards = Resource::ALL.len() as f32;
        card_width * cards + GAP * (cards - 1.0)
    }

    /// The row's height in dialog units, with cards `card_width` wide.
    pub(in super::super) fn height(card_width: f32) -> f32 {
        card_width / CARD_ASPECT
    }
}

impl Screen<'_> {
    /// Draws `row` with its top left at `at`, in dialog units, its cards `card_width` wide
    /// in [`Resource::ALL`] order.
    pub(in super::super) fn resource_row(
        &mut self,
        row: ResourceRow,
        at: UiPoint,
        card_width: f32,
        cards: RowCards<'_>,
    ) {
        for resource in Resource::ALL {
            let rect = ResourceRow::card_rect(at, card_width, resource);
            self.row_card(row, resource, rect, &cards);
        }
    }

    /// Makes the count badges of `row`, drawn at `at` with cards `card_width` wide and
    /// showing `counts`, take clicks as [`ResourceRow::badge_id`]. Draw it after the row,
    /// so a badge takes the clicks on it rather than the card under it.
    pub(in super::super) fn badge_buttons(
        &mut self,
        row: ResourceRow,
        at: UiPoint,
        card_width: f32,
        counts: ResourceCounts,
    ) {
        let counted = Resource::ALL
            .into_iter()
            .filter(|&resource| counts.get(resource) > 0);
        for resource in counted {
            let badge = badge_rect(ResourceRow::card_rect(at, card_width, resource));
            self.card_button(&row.badge_id(resource), badge, BADGE_SIZE * 0.5);
        }
    }

    /// The cards of `counts` side by side from `at`, `card_width` wide: one card for each
    /// resource it counts, with the count on it. They show an offer and take no clicks.
    pub(in super::super) fn offer_cards(
        &mut self,
        at: UiPoint,
        card_width: f32,
        counts: ResourceCounts,
    ) {
        let counted = Resource::ALL
            .into_iter()
            .filter(|&resource| counts.get(resource) > 0);
        for (slot, resource) in counted.enumerate() {
            let rect = slot_rect(at, card_width, slot);
            self.card_art(resource, rect);
            self.count_badge(rect, counts.get(resource));
        }
    }

    fn row_card(&mut self, row: ResourceRow, resource: Resource, rect: UiRect, cards: &RowCards) {
        self.card_art(resource, rect);
        let takes = (cards.takes)(resource);
        if !takes {
            self.panel(corners(rect), CARD_VEIL, radius::CARD);
        }
        if let Some(count) = cards.counts.map(|counts| counts.get(resource)) {
            self.count_badge(rect, count);
        }
        if takes {
            self.card_button(&row.card_id(resource), rect, radius::CARD);
        }
    }

    /// `resource`'s card art filling the card at `rect`.
    fn card_art(&mut self, resource: Resource, rect: UiRect) {
        let image = self.ui.image(resource_art(resource));
        let art = StylePatch {
            text_color: Some(CARD_ART_TINT),
            pointer_events: Some(PointerEvents::None),
            ..Default::default()
        };
        self.place(image, corners(art_rect(rect)), art);
    }

    /// A gold badge with `count` at the top right of the card at `rect`, unless it is 0.
    fn count_badge(&mut self, rect: UiRect, count: u32) {
        if count == 0 {
            return;
        }
        let badge = badge_rect(rect);
        let (x, y) = (badge.min.x, badge.min.y);
        self.panel(corners(badge), CARD_BADGE, BADGE_SIZE * 0.5);
        let label = [x + 8.0, y + 4.0, BADGE_SIZE - 8.0, BADGE_SIZE - 4.0];
        self.text(label, count.to_string(), BADGE);
    }

    /// A clear button over `rect`, with corners of `corner` radius, that takes its clicks
    /// as `id` and edges `rect` while the pointer is on it.
    fn card_button(&mut self, id: &str, rect: UiRect, corner: f32) {
        let hover = StylePatch {
            border: Some(Border::solid(CARD_HOVER_EDGE, 2.0 * EDGE_WIDTH)),
            ..Default::default()
        };
        let node = self.ui.sized_box();
        let node = node.id(self.ui, id);
        let node = node.hover_style(self.ui, hover);
        let look = StylePatch {
            background: Some(UiColor::TRANSPARENT),
            radius: Some(CornerRadius::all(corner * self.scale)),
            pointer_events: Some(PointerEvents::Auto),
            ..Default::default()
        };
        self.place(node, corners(rect), look);
    }
}

/// The card at `slot`, counted from the left, of a row drawn at `at` with cards
/// `card_width` wide.
fn slot_rect(at: UiPoint, card_width: f32, slot: usize) -> UiRect {
    let x = at.x + (card_width + GAP) * slot as f32;
    let size = UiSize::new(card_width, ResourceRow::height(card_width));
    UiRect::from_min_size(UiPoint::new(x, at.y), size)
}

/// Where the count badge sits on the card at `rect`: over its top right corner.
fn badge_rect(rect: UiRect) -> UiRect {
    let min = UiPoint::new(rect.max.x - BADGE_SIZE * 0.7, rect.min.y - BADGE_SIZE * 0.3);
    UiRect::from_min_size(min, UiSize::new(BADGE_SIZE, BADGE_SIZE))
}

/// `rect` as the left, top, width and height a [`Screen`] places by.
fn corners(rect: UiRect) -> [f32; 4] {
    [rect.min.x, rect.min.y, rect.width(), rect.height()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_card_of_two_rows_has_its_own_id() {
        let rows = [ResourceRow { name: "give" }, ResourceRow { name: "want" }];
        let mut ids: Vec<String> = rows
            .into_iter()
            .flat_map(|row| Resource::ALL.map(|resource| row.card_id(resource)))
            .collect();
        let all = ids.len();
        ids.sort();
        ids.dedup();
        assert_eq!(ids.len(), all);
        assert_eq!(all, 10);
    }
}
