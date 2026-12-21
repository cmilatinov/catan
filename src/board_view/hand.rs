//! The active player's hand as a fan of cards along the bottom of the screen. The layout
//! is pure: it turns the hand's cards, the area the hand may fill and the hovered card
//! into where each card is drawn, so it is tested without rendering.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use crate::rules::{DevelopmentCard, HeldDevelopmentCard, Resource, ResourceCounts};

/// What a card in the hand is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum CardFace {
    Resource(Resource),
    Development(DevelopmentCard),
}

impl CardFace {
    fn is_development(self) -> bool {
        matches!(self, Self::Development(_))
    }
}

/// One card in the hand: its face and which copy of that face it is, counted from the
/// left. It names the same card from frame to frame while the hand does not change.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct CardId {
    pub(super) face: CardFace,
    pub(super) copy: u32,
}

/// The cards of a hand in fan order: resources in [`Resource::ALL`] order, then the
/// development cards in the order they were bought.
pub(super) fn hand_cards(
    resources: &ResourceCounts,
    development: &[HeldDevelopmentCard],
) -> Vec<CardId> {
    let resource_faces = Resource::ALL.into_iter().flat_map(|resource| {
        (0..resources.get(resource)).map(move |_| CardFace::Resource(resource))
    });
    let development_faces = development
        .iter()
        .map(|held| CardFace::Development(held.card));
    let mut cards: Vec<CardId> = Vec::new();
    for face in resource_faces.chain(development_faces) {
        let copy = cards.iter().filter(|card| card.face == face).count() as u32;
        cards.push(CardId { face, copy });
    }
    cards
}

/// Where one card is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CardPlacement {
    pub(super) id: CardId,
    /// The card's place in the fan, before hover moves it.
    pub(super) slot: UiRect,
    /// Where the card is drawn: its slot, or lifted and enlarged while hovered.
    pub(super) rect: UiRect,
    /// The clockwise tilt about the card's centre, in radians.
    pub(super) rotation: f32,
    /// How far the card's bottom edge rose above its slot's.
    pub(super) lift: f32,
    pub(super) hovered: bool,
}

impl CardPlacement {
    /// Whether `point` is on the card in its slot, tilted as it is drawn there.
    fn slot_contains(&self, point: UiPoint) -> bool {
        let centre = centre(self.slot);
        let (sin, cos) = (-self.rotation).sin_cos();
        let x = point.x - centre.x;
        let y = point.y - centre.y;
        let local_x = x * cos - y * sin;
        let local_y = x * sin + y * cos;
        local_x.abs() <= self.slot.width() * 0.5 && local_y.abs() <= self.slot.height() * 0.5
    }
}

/// The whole hand, card by card in fan order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct HandLayout {
    pub(super) cards: Vec<CardPlacement>,
}

impl HandLayout {
    /// The cards back to front: in fan order, with the hovered card last so it draws on
    /// top.
    pub(super) fn paint_order(&self) -> impl Iterator<Item = &CardPlacement> {
        let resting = self.cards.iter().filter(|card| !card.hovered);
        resting.chain(self.cards.iter().filter(|card| card.hovered))
    }

    /// The card under `point`. A hovered card keeps the pointer over both its slot and
    /// its enlarged rect, so it does not flicker as it rises; otherwise the frontmost
    /// card whose slot holds the point.
    pub(super) fn card_at(&self, point: UiPoint) -> Option<CardId> {
        let hovered = self.cards.iter().find(|card| card.hovered);
        if let Some(card) = hovered {
            if card.rect.contains(point) || card.slot_contains(point) {
                return Some(card.id);
            }
        }
        self.cards
            .iter()
            .rev()
            .find(|card| card.slot_contains(point))
            .map(|card| card.id)
    }

    /// Whether `point` is on any card, so a click there is not a board pick.
    pub(super) fn contains(&self, point: UiPoint) -> bool {
        self.card_at(point).is_some()
    }
}

/// Card sizes and spacing at a 1080-pixel-high viewport; they scale with the height.
mod metrics {
    /// A resting card's height.
    pub(super) const CARD_HEIGHT: f32 = 210.0;
    /// A card's width over its height, as the card art frames it.
    pub(super) const CARD_ASPECT: f32 = 848.0 / 993.0;
    /// The widest step between neighbouring cards, as a share of a card's width.
    pub(super) const MAX_STEP: f32 = 0.62;
    /// The extra space between the last resource and the first development card, as a
    /// share of a card's width.
    pub(super) const DEVELOPMENT_GAP: f32 = 0.3;
    /// The widest the fan grows before it squeezes its cards tighter.
    pub(super) const MAX_FAN_WIDTH: f32 = 1000.0;
    /// The space between the fan and the area's sides.
    pub(super) const MARGIN: f32 = 18.0;
    /// The space under the middle of the fan, which leaves room for the arc and tilt
    /// of the outer cards.
    pub(super) const BOTTOM_MARGIN: f32 = 44.0;
    /// The tilt of a card one reference distance from the fan's centre, in radians.
    pub(super) const TILT: f32 = 0.11;
    /// How far a card one reference distance from the centre drops below the middle.
    pub(super) const ARC_DROP: f32 = 26.0;
    /// The reference distance for the tilt and the drop.
    pub(super) const ARC_REACH: f32 = 500.0;
    /// How much bigger a hovered card is drawn.
    pub(super) const HOVER_SCALE: f32 = 1.45;
    /// How far a hovered card's bottom edge rises.
    pub(super) const HOVER_LIFT: f32 = 40.0;
    /// The height the metrics are given at.
    pub(super) const REFERENCE_HEIGHT: f32 = 1080.0;
}

/// The fan's measurements in one area.
struct Fan {
    scale: f32,
    card: UiSize,
    step: f32,
    development_gap: f32,
    left: f32,
    centre: f32,
    bottom: f32,
}

impl Fan {
    fn new(cards: &[CardId], area: UiRect) -> Self {
        let scale = area.height() / metrics::REFERENCE_HEIGHT;
        let height = metrics::CARD_HEIGHT * scale;
        let card = UiSize::new(height * metrics::CARD_ASPECT, height);
        let development_gap = if mixed(cards) {
            metrics::DEVELOPMENT_GAP * card.width
        } else {
            0.0
        };
        let room =
            (area.width() - 2.0 * metrics::MARGIN * scale).min(metrics::MAX_FAN_WIDTH * scale);
        let steps = cards.len().saturating_sub(1) as f32;
        let squeezed = (room - card.width - development_gap) / steps.max(1.0);
        let step = squeezed.min(metrics::MAX_STEP * card.width).max(0.0);
        let width = card.width + development_gap + step * steps;
        let centre = (area.min.x + area.max.x) * 0.5;
        Self {
            scale,
            card,
            step,
            development_gap,
            left: centre - width * 0.5,
            centre,
            bottom: area.max.y - metrics::BOTTOM_MARGIN * scale,
        }
    }

    /// The resting place of the card at `index`.
    fn slot(&self, index: usize, card: CardId) -> Slot {
        let gap = if card.face.is_development() {
            self.development_gap
        } else {
            0.0
        };
        let left = self.left + self.step * index as f32 + gap;
        let offset =
            (left + self.card.width * 0.5 - self.centre) / (metrics::ARC_REACH * self.scale);
        let drop = offset * offset * metrics::ARC_DROP * self.scale;
        let top = self.bottom - self.card.height + drop;
        let rect = UiRect::from_min_size(UiPoint::new(left, top), self.card);
        Slot {
            rect,
            tilt: offset * metrics::TILT,
        }
    }

    /// The hovered card's rect: upright, enlarged about its slot's bottom centre and
    /// lifted, kept inside `area`.
    fn raised(&self, slot: UiRect, area: UiRect) -> UiRect {
        let size = UiSize::new(
            self.card.width * metrics::HOVER_SCALE,
            self.card.height * metrics::HOVER_SCALE,
        );
        let bottom = self.bottom - metrics::HOVER_LIFT * self.scale;
        let left = (centre(slot).x - size.width * 0.5)
            .min(area.max.x - size.width)
            .max(area.min.x);
        UiRect::from_min_size(UiPoint::new(left, bottom - size.height), size)
    }
}

/// A card's resting place in the fan.
struct Slot {
    rect: UiRect,
    /// The clockwise tilt about the card's centre, in radians.
    tilt: f32,
}

/// Whether the hand holds both resource and development cards, so a gap parts them.
fn mixed(cards: &[CardId]) -> bool {
    let development = cards.iter().any(|card| card.face.is_development());
    development && cards.iter().any(|card| !card.face.is_development())
}

fn centre(rect: UiRect) -> UiPoint {
    UiPoint::new(
        (rect.min.x + rect.max.x) * 0.5,
        (rect.min.y + rect.max.y) * 0.5,
    )
}

/// Lays `cards` out as a fan centred along the bottom of `area`, the part of the viewport
/// the hand may fill, with `hovered` lifted and enlarged above it.
pub(super) fn layout(cards: &[CardId], area: UiRect, hovered: Option<CardId>) -> HandLayout {
    let fan = Fan::new(cards, area);
    let cards = cards
        .iter()
        .enumerate()
        .map(|(index, &id)| {
            let Slot { rect: slot, tilt } = fan.slot(index, id);
            let hovered = hovered == Some(id);
            let rect = if hovered {
                fan.raised(slot, area)
            } else {
                slot
            };
            CardPlacement {
                id,
                slot,
                rect,
                rotation: if hovered { 0.0 } else { tilt },
                lift: slot.max.y - rect.max.y,
                hovered,
            }
        })
        .collect();
    HandLayout { cards }
}

#[cfg(test)]
mod tests;
