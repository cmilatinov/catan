//! The active player's hand as a fan of cards along the bottom of the screen. The layout
//! is pure: it turns the hand's cards, the area the hand may fill and the hovered or held
//! card into where each card belongs, so it is tested without rendering. The cards on the
//! screen spring towards those places; see `hand_motion`. The player arranges the cards by
//! dragging; see `hand_order`.
//!
//! A step that asks for cards, such as the discard on a 7 or a trade, holds a
//! [`Selection`]: the player clicks cards to raise them as selected and clicks again to
//! drop them.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use crate::rules::{
    DevelopmentCard, GameState, HeldDevelopmentCard, PlayerId, Resource, ResourceCounts,
};

/// What a card in the hand is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) enum CardFace {
    Resource(Resource),
    Development(DevelopmentCard),
}

impl CardId {
    /// Whether the card is a resource, the only kind traded and discarded.
    pub(super) fn is_resource(self) -> bool {
        !self.face.is_development()
    }

    /// Whether the two cards are in the same group of the hand, so either can take the
    /// other's place.
    pub(super) fn groups_with(self, other: Self) -> bool {
        self.is_resource() == other.is_resource()
    }
}

impl CardFace {
    /// Whether the two are the same kind of card, whatever picture a knight shows.
    pub(super) fn is_kind_of(self, other: Self) -> bool {
        let knight = |face| matches!(face, Self::Development(DevelopmentCard::Knight(_)));
        self == other || (knight(self) && knight(other))
    }

    /// The place of this kind of card in a sorted hand.
    pub(super) fn rank(self) -> usize {
        match self {
            Self::Development(DevelopmentCard::Knight(_)) => 0,
            Self::Development(DevelopmentCard::RoadBuilding) => 1,
            Self::Development(DevelopmentCard::YearOfPlenty) => 2,
            Self::Development(DevelopmentCard::Monopoly) => 3,
            Self::Development(DevelopmentCard::VictoryPoint) => 4,
            Self::Resource(Resource::Wood) => 5,
            Self::Resource(Resource::Wheat) => 6,
            Self::Resource(Resource::Sheep) => 7,
            Self::Resource(Resource::Brick) => 8,
            Self::Resource(Resource::Stone) => 9,
        }
    }

    fn is_development(self) -> bool {
        matches!(self, Self::Development(_))
    }
}

/// One card in the hand: its face and which copy of that face it is, counted from the one
/// held longest. It names the same card from frame to frame while the hand does not change,
/// wherever the player puts it.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct CardId {
    pub(super) face: CardFace,
    pub(super) copy: u32,
}

/// The cards of a hand before the player arranges it: the development cards in the order
/// they were bought, then the resources in [`Resource::ALL`] order.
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
    numbered(development_faces.chain(resource_faces))
}

/// `player`'s whole hand, before they arrange it.
pub(super) fn cards_of(state: &GameState, player: PlayerId) -> Vec<CardId> {
    hand_cards(&state.player(player).hand, state.development_cards(player))
}

/// The cards with `faces`, each numbered among the copies of its face.
pub(super) fn numbered(faces: impl Iterator<Item = CardFace>) -> Vec<CardId> {
    let mut cards: Vec<CardId> = Vec::new();
    for face in faces {
        let copy = cards.iter().filter(|card| card.face == face).count() as u32;
        cards.push(CardId { face, copy });
    }
    cards
}

/// Where a card is drawn: its rect and its clockwise tilt about its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CardPose {
    pub(super) rect: UiRect,
    pub(super) rotation: f32,
}

/// One card as it is drawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct DrawnCard {
    pub(super) face: CardFace,
    pub(super) pose: CardPose,
    /// The card's size as a share of its size at rest in the hand.
    pub(super) scale: f32,
    pub(super) selected: bool,
    pub(super) dimmed: bool,
    pub(super) opacity: f32,
}

/// A card the player holds with the pointer.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct HeldCard {
    pub(super) id: CardId,
    pub(super) centre: UiPoint,
    /// The clockwise tilt about the centre, in radians.
    pub(super) lean: f32,
}

/// Where one card belongs.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CardPlacement {
    pub(super) id: CardId,
    /// The card's place in the resting fan, whatever the pointer is on.
    pub(super) slot: UiRect,
    /// The clockwise tilt of the card in its slot, in radians.
    slot_rotation: f32,
    /// Where the card belongs now: its slot, pushed aside by a hovered neighbour, or lifted
    /// and enlarged while hovered.
    pub(super) rect: UiRect,
    /// The clockwise tilt about the card's centre, in radians.
    pub(super) rotation: f32,
    /// How far the card's bottom edge rose above its slot's.
    pub(super) lift: f32,
    pub(super) hovered: bool,
    /// Whether the player holds the card, so it is out of the fan and follows the pointer.
    pub(super) held: bool,
    /// Whether the card is in the dialog's selection, so it is raised out of the fan.
    pub(super) selected: bool,
    /// Whether the card cannot be played this turn, so it is drawn dimmed.
    pub(super) dimmed: bool,
}

impl CardPlacement {
    pub(super) fn pose(&self) -> CardPose {
        CardPose {
            rect: self.rect,
            rotation: self.rotation,
        }
    }

    /// How far selecting the card raises it.
    fn select_rise(&self) -> f32 {
        self.slot.height() * metrics::SELECT_LIFT / metrics::CARD_HEIGHT
    }

    /// The card's slot, raised along the card's tilt while the card is selected.
    fn resting(&self) -> UiRect {
        let rise = if self.selected {
            self.select_rise()
        } else {
            0.0
        };
        let (sin, cos) = self.slot_rotation.sin_cos();
        let min = UiPoint::new(self.slot.min.x + rise * sin, self.slot.min.y - rise * cos);
        UiRect::from_min_size(min, self.slot.size())
    }

    /// Whether `point` is on the resting card, or below it, down to the screen's edge.
    fn rests_at(&self, point: UiPoint) -> bool {
        let rest = self.resting();
        let centre = centre(rest);
        let (sin, cos) = (-self.slot_rotation).sin_cos();
        let x = point.x - centre.x;
        let y = point.y - centre.y;
        let local_x = x * cos - y * sin;
        let local_y = x * sin + y * cos;
        local_x.abs() <= rest.width() * 0.5 && local_y >= -rest.height() * 0.5
    }
}

/// The cards a dialog picked from the hand. The dialog sets how many it needs, and the
/// selection takes no more than that.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(super) struct Selection {
    needed: u32,
    cards: Vec<CardId>,
}

impl Selection {
    /// An empty selection for a dialog that needs `needed` cards.
    pub(super) fn of(needed: u32) -> Self {
        Self {
            needed,
            cards: Vec::new(),
        }
    }

    /// An empty selection with no limit, for a dialog such as a trade offer that takes as
    /// many cards as the player picks.
    pub(super) fn open() -> Self {
        Self::of(u32::MAX)
    }

    /// Drops `card` if it is selected, or selects it while the selection has room.
    pub(super) fn toggle(&mut self, card: CardId) {
        if self.contains(card) {
            self.cards.retain(|&selected| selected != card);
        } else if self.left() > 0 {
            self.cards.push(card);
        }
    }

    /// Selects the first copy of `face` in `hand` that is not selected yet, while the
    /// selection has room.
    pub(super) fn pick(&mut self, hand: &[CardId], face: CardFace) {
        let next = hand
            .iter()
            .find(|&&card| card.face == face && !self.contains(card));
        if let Some(&card) = next {
            self.toggle(card);
        }
    }

    /// Drops the copy of `face` selected last, if one is.
    pub(super) fn unpick(&mut self, face: CardFace) {
        let last = self.cards.iter().rposition(|card| card.face == face);
        if let Some(index) = last {
            self.cards.remove(index);
        }
    }

    /// Whether the selection holds a copy of `face` from `hand` and room for another.
    pub(super) fn can_pick(&self, hand: &[CardId], face: CardFace) -> bool {
        self.left() > 0
            && hand
                .iter()
                .any(|&card| card.face == face && !self.contains(card))
    }

    pub(super) fn contains(&self, card: CardId) -> bool {
        self.cards.contains(&card)
    }

    /// How many cards are selected.
    pub(super) fn count(&self) -> u32 {
        self.cards.len() as u32
    }

    /// How many more cards the dialog needs.
    pub(super) fn left(&self) -> u32 {
        self.needed.saturating_sub(self.count())
    }

    /// Whether the selection holds exactly the cards the dialog needs.
    pub(super) fn is_complete(&self) -> bool {
        self.count() == self.needed
    }

    /// The selected resource cards, counted by resource.
    pub(super) fn resources(&self) -> ResourceCounts {
        let mut counts = ResourceCounts::default();
        for card in &self.cards {
            if let CardFace::Resource(resource) = card.face {
                counts.add(resource, 1);
            }
        }
        counts
    }
}

/// The whole hand, card by card in fan order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct HandLayout {
    pub(super) cards: Vec<CardPlacement>,
}

impl HandLayout {
    /// The card under `point`: the frontmost card whose resting place holds it, or the
    /// hovered card where it reaches above the fan. The resting places stand still however
    /// the hovered card changes, so the hover never flickers.
    pub(super) fn card_at(&self, point: UiPoint) -> Option<CardId> {
        let resting = self
            .cards
            .iter()
            .rev()
            .find(|card| !card.held && card.rests_at(point));
        let raised = || {
            self.cards
                .iter()
                .find(|card| card.hovered && card.rect.contains(point))
        };
        resting.or_else(raised).map(|card| card.id)
    }

    /// The same hand with the cards in `selection` marked and raised out of the fan. A
    /// hovered card keeps its hover rect.
    pub(super) fn selecting(mut self, selection: &Selection) -> Self {
        for card in &mut self.cards {
            card.selected = selection.contains(card.id);
            if card.selected && !card.hovered && !card.held {
                let aside = card.rect.min.x - card.slot.min.x;
                let resting = card.resting();
                let min = UiPoint::new(resting.min.x + aside, resting.min.y);
                card.rect = UiRect::from_min_size(min, resting.size());
                card.lift = card.select_rise();
            }
        }
        self
    }

    /// The same hand with the cards `playable` refuses marked dimmed.
    pub(super) fn dimming(mut self, playable: impl Fn(CardId) -> bool) -> Self {
        for card in &mut self.cards {
            card.dimmed = !playable(card.id);
        }
        self
    }

    /// Whether `point` is on any card, so a click there is not a board pick.
    pub(super) fn contains(&self, point: UiPoint) -> bool {
        self.card_at(point).is_some()
    }
}

/// The viewport height the hand's sizes and speeds are given at. They scale with the height.
pub(super) const REFERENCE_HEIGHT: f32 = 1080.0;

/// Card sizes and spacing at [`REFERENCE_HEIGHT`].
mod metrics {
    /// A resting card's height.
    pub(super) const CARD_HEIGHT: f32 = 170.0;
    /// A card's width over its height, as the card art frames it.
    pub(super) const CARD_ASPECT: f32 = 848.0 / 993.0;
    /// The widest step between neighbouring cards, as a share of a card's width.
    pub(super) const MAX_STEP: f32 = 0.62;
    /// The empty space between the development cards and the resources, as a share of a
    /// card's width. It stays open however tight the cards of a group are squeezed.
    pub(super) const GROUP_GAP: f32 = 0.3;
    /// The widest the fan grows before it squeezes its cards tighter.
    pub(super) const MAX_FAN_WIDTH: f32 = 860.0;
    /// The space between the fan and the area's sides.
    pub(super) const MARGIN: f32 = 18.0;
    /// The space under the middle of the fan, which leaves room for the arc and tilt
    /// of the outer cards.
    pub(super) const BOTTOM_MARGIN: f32 = 32.0;
    /// The radius of the circle the cards' centres sit on, far below the screen. A
    /// smaller one bends the fan more.
    pub(super) const ARC_RADIUS: f32 = 1000.0;
    /// How much bigger a hovered card is drawn.
    pub(super) const HOVER_SCALE: f32 = 1.6;
    /// How far a hovered card pushes its neighbours aside. A card further away moves by
    /// this divided by its distance in cards. The space a held card lands in pushes the
    /// same way.
    pub(super) const HOVER_PUSH: f32 = 58.0;
    /// How much bigger a held card is drawn.
    pub(super) const HELD_SCALE: f32 = 1.12;
    /// How far a hovered card's bottom edge rises.
    pub(super) const HOVER_LIFT: f32 = 30.0;
    /// How far a selected card rises out of the fan.
    pub(super) const SELECT_LIFT: f32 = 42.0;
}

/// The fan's measurements in one area.
struct Fan {
    scale: f32,
    card: UiSize,
    step: f32,
    /// How much further than a step the resources are from the development cards.
    parting: f32,
    left: f32,
    centre: f32,
    bottom: f32,
}

impl Fan {
    fn new(cards: &[CardId], area: UiRect) -> Self {
        let scale = area.height() / REFERENCE_HEIGHT;
        let height = metrics::CARD_HEIGHT * scale;
        let card = UiSize::new(height * metrics::CARD_ASPECT, height);
        let mixed = mixed(cards);
        // From one group's last card to the other's first, where both groups are there.
        let across = if mixed {
            card.width * (1.0 + metrics::GROUP_GAP)
        } else {
            0.0
        };
        let room =
            (area.width() - 2.0 * metrics::MARGIN * scale).min(metrics::MAX_FAN_WIDTH * scale);
        let steps = cards.len().saturating_sub(1 + usize::from(mixed)) as f32;
        let squeezed = (room - card.width - across) / steps.max(1.0);
        let step = squeezed.min(metrics::MAX_STEP * card.width).max(0.0);
        let width = card.width + across + step * steps;
        let centre = (area.min.x + area.max.x) * 0.5;
        Self {
            scale,
            card,
            step,
            parting: if mixed { across - step } else { 0.0 },
            left: centre - width * 0.5,
            centre,
            bottom: area.max.y - metrics::BOTTOM_MARGIN * scale,
        }
    }

    /// The resting place of the card at `index`.
    fn slot(&self, index: usize, card: CardId) -> Slot {
        let parting = if card.is_resource() {
            self.parting
        } else {
            0.0
        };
        let left = self.left + self.step * index as f32 + parting;
        let radius = metrics::ARC_RADIUS * self.scale;
        let tilt = ((left + self.card.width * 0.5 - self.centre) / radius).asin();
        let drop = radius * (1.0 - tilt.cos());
        let top = self.bottom - self.card.height + drop;
        let rect = UiRect::from_min_size(UiPoint::new(left, top), self.card);
        Slot { rect, tilt }
    }

    /// The hovered card's rect: upright, enlarged about its slot's bottom centre and
    /// lifted, kept inside `area`.
    fn raised(&self, slot: UiRect, area: UiRect) -> UiRect {
        let size = UiSize::new(
            self.card.width * metrics::HOVER_SCALE,
            self.card.height * metrics::HOVER_SCALE,
        );
        let bottom = self.bottom - metrics::HOVER_LIFT * self.scale;
        let min = UiPoint::new(centre(slot).x - size.width * 0.5, bottom - size.height);
        beside(UiRect::from_min_size(min, size), 0.0, area)
    }

    /// The card `id` at `index`, pushed aside by what is at `opening`, if anything: the
    /// hovered card, or the space a held card lands in.
    fn resting(
        &self,
        index: usize,
        id: CardId,
        opening: Option<usize>,
        area: UiRect,
    ) -> CardPlacement {
        let slot = self.slot(index, id);
        let distance = opening.map_or(0, |opening| index as i32 - opening as i32);
        let rect = beside(slot.rect, self.push(distance), area);
        CardPlacement {
            id,
            slot: slot.rect,
            slot_rotation: slot.tilt,
            rect,
            rotation: slot.tilt,
            lift: slot.rect.max.y - rect.max.y,
            hovered: false,
            held: false,
            selected: false,
            dimmed: false,
        }
    }

    /// The card `id` at `index` while it is hovered.
    fn hovered(&self, index: usize, id: CardId, area: UiRect) -> CardPlacement {
        let resting = self.resting(index, id, None, area);
        let rect = self.raised(resting.slot, area);
        CardPlacement {
            rect,
            rotation: 0.0,
            lift: resting.slot.max.y - rect.max.y,
            hovered: true,
            ..resting
        }
    }

    /// How far a card `distance` cards right of the hovered one moves aside.
    fn push(&self, distance: i32) -> f32 {
        if distance == 0 {
            return 0.0;
        }
        metrics::HOVER_PUSH * self.scale / distance as f32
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

/// `rect` moved `aside` to the right, but kept between the sides of `area`.
fn beside(rect: UiRect, aside: f32, area: UiRect) -> UiRect {
    let left = (rect.min.x + aside)
        .min(area.max.x - rect.width())
        .max(area.min.x);
    UiRect::from_min_size(UiPoint::new(left, rect.min.y), rect.size())
}

pub(super) fn centre(rect: UiRect) -> UiPoint {
    UiPoint::new(
        (rect.min.x + rect.max.x) * 0.5,
        (rect.min.y + rect.max.y) * 0.5,
    )
}

/// Lays `cards` out as a fan centred along the bottom of `area`, the part of the viewport
/// the hand may fill, with `hovered` lifted and enlarged above it and its neighbours pushed
/// aside.
pub(super) fn layout(cards: &[CardId], area: UiRect, hovered: Option<CardId>) -> HandLayout {
    let fan = Fan::new(cards, area);
    let raised = cards.iter().position(|&card| hovered == Some(card));
    let cards = cards
        .iter()
        .enumerate()
        .map(|(index, &id)| match raised {
            Some(raised) if raised == index => fan.hovered(index, id, area),
            opening => fan.resting(index, id, opening, area),
        })
        .collect();
    HandLayout { cards }
}

/// Lays `cards` out like [`layout`] while the player holds one of them under the pointer.
/// The others slide apart round the place `landing`, counted from the left, or close up
/// where the held card does not come back to the hand.
pub(super) fn layout_around(
    cards: &[CardId],
    area: UiRect,
    held: HeldCard,
    landing: Option<usize>,
) -> HandLayout {
    let rest: Vec<CardId> = cards
        .iter()
        .copied()
        .filter(|&card| card != held.id)
        .collect();
    let mut hand = match landing {
        Some(landing) => layout_apart(&Fan::new(cards, area), &rest, area, landing),
        None => layout(&rest, area, None),
    };
    hand.cards.push(held_placement(held, area));
    hand
}

/// `rest` in the slots of `fan`, apart round the empty slot at `landing`.
fn layout_apart(fan: &Fan, rest: &[CardId], area: UiRect, landing: usize) -> HandLayout {
    let place = |(index, &id): (usize, &CardId)| {
        let index = index + usize::from(index >= landing);
        fan.resting(index, id, Some(landing), area)
    };
    HandLayout {
        cards: rest.iter().enumerate().map(place).collect(),
    }
}

/// Where in `cards`, counted from the left, `held` lands when it is let go: the nearest place
/// of its group. The places stand still while the others slide apart, so it never flickers.
pub(super) fn landing(cards: &[CardId], area: UiRect, held: HeldCard) -> Option<usize> {
    let fan = Fan::new(cards, area);
    let off = |index, id| (centre(fan.slot(index, id).rect).x - held.centre.x).abs();
    cards
        .iter()
        .enumerate()
        .filter(|(_, card)| card.groups_with(held.id))
        .map(|(index, &id)| (index, off(index, id)))
        .min_by(|(_, one), (_, other)| one.total_cmp(other))
        .map(|(index, _)| index)
}

fn held_placement(held: HeldCard, area: UiRect) -> CardPlacement {
    let height = metrics::CARD_HEIGHT * area.height() / REFERENCE_HEIGHT;
    let size = UiSize::new(height * metrics::CARD_ASPECT, height);
    let slot = centred(held.centre, size);
    let scale = metrics::HELD_SCALE;
    let rect = centred(
        held.centre,
        UiSize::new(size.width * scale, size.height * scale),
    );
    CardPlacement {
        id: held.id,
        slot,
        slot_rotation: held.lean,
        rect,
        rotation: held.lean,
        lift: 0.0,
        hovered: false,
        held: true,
        selected: false,
        dimmed: false,
    }
}

/// A rect of `size` about `centre`.
fn centred(centre: UiPoint, size: UiSize) -> UiRect {
    let min = UiPoint::new(centre.x - size.width * 0.5, centre.y - size.height * 0.5);
    UiRect::from_min_size(min, size)
}

/// The highest a card of a hand laid out in `area` reaches, hovered or selected, so a
/// dialog above the hand can keep clear of it.
pub(super) fn reach(area: UiRect) -> f32 {
    let scale = area.height() / REFERENCE_HEIGHT;
    let hovered_top =
        metrics::BOTTOM_MARGIN + metrics::HOVER_LIFT + metrics::CARD_HEIGHT * metrics::HOVER_SCALE;
    area.max.y - hovered_top * scale
}

/// A card's width over its height, for widgets that draw cards outside the hand.
pub(super) const CARD_ASPECT: f32 = metrics::CARD_ASPECT;

#[cfg(test)]
mod tests;
