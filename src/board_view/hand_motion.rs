//! The hand in motion. The hand's layout says where every card belongs, and here each
//! drawn card springs towards its place: a hovered card rises, its neighbours slide apart,
//! a held card follows the pointer, a card that leaves the hand flies to the table and a
//! gained one flies in.
//!
//! Only drawing uses the moving cards. Clicks and hover read the layout, so motion neither
//! blocks input nor feeds back into what the pointer is on.

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use crate::rules::PlayerId;

use super::hand::{
    self, CardFace, CardId, CardPlacement, CardPose, DrawnCard, HandLayout, Selection,
    REFERENCE_HEIGHT,
};
use super::hand_order::KeptCards;
use super::spring::{Spring, SpringKind, SpringTarget};

/// How a card moves within the hand.
const HAND: SpringKind = SpringKind::new(320.0, 27.0);
/// How the held card moves after the pointer.
const HELD: SpringKind = SpringKind::new(900.0, 48.0);
/// How a card leaves for the table.
const LEAVING: SpringKind = SpringKind::new(150.0, 21.0);

/// Where a leaving card heads, as shares of the viewport: the middle of the table.
const TABLE_X: f32 = 0.5;
const TABLE_Y: f32 = 0.48;
/// The size a leaving card shrinks towards, as a share of a card's size in the hand.
const TABLE_SCALE: f32 = 0.2;
/// The size at which a leaving card is gone.
const GONE_SCALE: f32 = 0.25;
/// How fast a leaving card turns solid with its size above [`GONE_SCALE`].
const FADE: f32 = 3.0;

/// Where a gained card comes in from: beside the buttons that buy and trade, at the right
/// edge. The distances are in pixels at the reference height.
const ENTRY_RIGHT: f32 = 70.0;
const ENTRY_TOP: f32 = 640.0;
const ENTRY_TILT: f32 = 0.44;
const ENTRY_SCALE: f32 = 0.4;

/// The hand a screen shows: whose it is and where its cards belong.
#[derive(Clone, Debug, PartialEq)]
pub(super) struct ShownHand {
    pub(super) player: PlayerId,
    pub(super) layout: HandLayout,
}

/// A hand a dialog shows to pick resource cards from or to look at.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct PickedHand {
    pub(super) player: PlayerId,
    /// The cards picked so far.
    pub(super) selection: Selection,
}

impl PickedHand {
    /// `layout` with the picked cards raised and the development cards, which no dialog
    /// takes, dimmed.
    pub(super) fn mark(&self, layout: HandLayout) -> HandLayout {
        layout
            .selecting(&self.selection)
            .dimming(CardId::is_resource)
    }
}

/// What an open dialog does with the hand.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum DialogHand {
    /// It shows this hand.
    Shown(PickedHand),
    /// It hides every hand while the screen passes to another player.
    Covered,
}

/// The cards of the hand on the screen, each on its way to its place.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct HandMotion {
    /// The hand on the screen, while no dialog covers it.
    shown: Option<ShownHand>,
    viewport: UiRect,
    /// The card the player let go over the table, until its play goes through.
    playing: Option<CardId>,
    /// The cards of the shown hand that have not landed in it yet.
    awaited: Vec<CardId>,
    cards: Vec<MovingCard>,
    leaving: Vec<MovingCard>,
}

impl HandMotion {
    /// Whose hand is on the screen.
    pub(super) fn player(&self) -> Option<PlayerId> {
        self.shown.as_ref().map(|shown| shown.player)
    }

    /// Where `card` belongs in the hand, if `player`'s hand is on the screen.
    pub(super) fn place(&self, player: PlayerId, card: CardId) -> Option<CardPose> {
        let shown = self.shown.as_ref().filter(|shown| shown.player == player)?;
        let placed = shown.layout.cards.iter().find(|placed| placed.id == card);
        placed.map(CardPlacement::pose)
    }

    /// Notes that the player on the screen plays `card`, so that copy leaves when the play
    /// goes through, however much later that is.
    pub(super) fn play(&mut self, card: CardId) {
        self.playing = Some(card);
    }

    /// Takes the card with `face` that `player` played off the hand, and returns where it was,
    /// if their hand is on the screen: the one they let go over the table, or else the oldest
    /// copy.
    pub(super) fn take(&mut self, player: PlayerId, face: CardFace) -> Option<CardPose> {
        if self.player() != Some(player) {
            return None;
        }
        let cards = self.cards.iter().enumerate();
        let (index, _) = cards
            .filter(|(_, card)| card.target.id.face == face)
            .min_by_key(|(_, card)| {
                let id = card.target.id;
                (self.playing != Some(id), id.copy)
            })?;
        let card = self.cards.remove(index);
        self.playing = Some(card.target.id);
        Some(card.drawn(1.0).pose)
    }

    /// Whether the hand on the screen has cards to arrange.
    pub(super) fn arrangeable(&self) -> bool {
        let shown = self.shown.as_ref();
        shown.is_some_and(|shown| shown.layout.cards.len() > 1)
    }

    /// The card the player plays and the ones they picked when the hand was last shown.
    pub(super) fn offered(&self) -> Vec<CardId> {
        let picked = self.cards.iter().filter(|card| card.target.selected);
        let picked = picked.map(|card| card.target.id);
        self.playing.into_iter().chain(picked).collect()
    }

    /// Sends the cards of the hand on the screen that are not in `kept` to the table. The
    /// rest keep moving under their new ids.
    pub(super) fn keep(&mut self, kept: &KeptCards) {
        for mut card in std::mem::take(&mut self.cards) {
            match kept.now(card.target.id) {
                Some(id) => {
                    card.target.id = id;
                    self.cards.push(card);
                }
                None => self.leaving.push(card),
            }
        }
        self.playing = self.playing.and_then(|card| kept.now(card));
    }

    /// Moves the cards towards `shown` in `viewport`, without the cards `awaited` that are
    /// still on their way to it. A hand that was not on the screen before is in place at
    /// once.
    pub(super) fn show(&mut self, shown: ShownHand, viewport: UiRect, awaited: Vec<CardId>) {
        if self.player() != Some(shown.player) || self.viewport != viewport {
            self.cover();
        }
        let fresh = self.shown.is_none();
        let mut moving = std::mem::take(&mut self.cards);
        let cards = shown.layout.cards.iter().copied();
        for target in cards.filter(|card| !awaited.contains(&card.id)) {
            let known = moving.iter().position(|card| card.target.id == target.id);
            let card = match known {
                Some(index) => moving.swap_remove(index).toward(target),
                None if fresh || self.awaited.contains(&target.id) => MovingCard::in_place(target),
                None => MovingCard::entering(target, viewport),
            };
            self.cards.push(card);
        }
        self.awaited = awaited;
        self.shown = Some(shown);
        self.viewport = viewport;
    }

    /// Takes the hand off the screen. Cards on their way to the table go on.
    pub(super) fn cover(&mut self) {
        self.shown = None;
        self.playing = None;
        self.awaited.clear();
        self.cards.clear();
    }

    /// Moves every card `seconds` on.
    pub(super) fn advance(&mut self, seconds: f32) {
        if seconds <= 0.0 {
            return;
        }
        for card in &mut self.cards {
            card.advance(seconds);
        }
        for card in &mut self.leaving {
            card.leave(self.viewport, seconds);
        }
        self.leaving.retain(|card| card.fade() > 0.0);
    }

    /// The cards as they are now, back to front: leaving, in the hand, then the hovered
    /// and the held card.
    pub(super) fn drawn(&self) -> Vec<DrawnCard> {
        let leaving = self.leaving.iter().map(|card| card.drawn(card.fade()));
        let raised = |card: &&MovingCard| card.target.hovered || card.target.held;
        let resting = self.cards.iter().filter(|card| !raised(card));
        let front = self.cards.iter().filter(raised);
        let hand = resting.chain(front).map(|card| card.drawn(1.0));
        leaving.chain(hand).collect()
    }
}

/// A card's centre, clockwise tilt in radians and size as a share of its size at rest.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Pose {
    x: f32,
    y: f32,
    rotation: f32,
    scale: f32,
}

impl Pose {
    /// Where `card` belongs.
    fn of(card: &CardPlacement) -> Self {
        let centre = hand::centre(card.rect);
        Self {
            x: centre.x,
            y: centre.y,
            rotation: card.rotation,
            scale: card.rect.height() / card.slot.height(),
        }
    }
}

/// One card on its springs.
#[derive(Clone, Copy, Debug, PartialEq)]
struct MovingCard {
    /// Where the card belongs.
    target: CardPlacement,
    /// Where it belonged a frame ago, while the player holds it.
    held_from: Option<Pose>,
    x: Spring,
    y: Spring,
    rotation: Spring,
    scale: Spring,
}

impl MovingCard {
    /// A card at rest at `pose` that belongs at `target`.
    fn at(pose: Pose, target: CardPlacement) -> Self {
        Self {
            target,
            held_from: None,
            x: Spring::at_rest(pose.x),
            y: Spring::at_rest(pose.y),
            rotation: Spring::at_rest(pose.rotation),
            scale: Spring::at_rest(pose.scale),
        }
    }

    fn in_place(target: CardPlacement) -> Self {
        Self::at(Pose::of(&target), target)
    }

    /// A gained card about to fly in over `viewport`.
    fn entering(target: CardPlacement, viewport: UiRect) -> Self {
        let scale = viewport.height() / REFERENCE_HEIGHT;
        let entry = Pose {
            x: viewport.max.x - ENTRY_RIGHT * scale,
            y: viewport.min.y + ENTRY_TOP * scale,
            rotation: ENTRY_TILT,
            scale: ENTRY_SCALE,
        };
        Self::at(entry, target)
    }

    /// The same card on its way to a new place.
    fn toward(self, target: CardPlacement) -> Self {
        let held_on = self.target.held && target.held;
        Self {
            target,
            held_from: held_on.then(|| Pose::of(&self.target)),
            ..self
        }
    }

    fn advance(&mut self, seconds: f32) {
        let kind = if self.target.held { HELD } else { HAND };
        let to = Pose::of(&self.target);
        self.pull(kind, self.held_from.unwrap_or(to), to, seconds);
    }

    /// Moves on towards the middle of the table in `viewport`.
    fn leave(&mut self, viewport: UiRect, seconds: f32) {
        let table = Pose {
            x: viewport.min.x + viewport.width() * TABLE_X,
            y: viewport.min.y + viewport.height() * TABLE_Y,
            rotation: 0.0,
            scale: TABLE_SCALE,
        };
        self.pull(LEAVING, table, table, seconds);
    }

    /// Moves `seconds` on towards a place that went steadily from `from` to `to` meanwhile.
    fn pull(&mut self, kind: SpringKind, from: Pose, to: Pose, seconds: f32) {
        let target = |from: f32, to: f32| SpringTarget {
            at: to,
            speed: (to - from) / seconds,
        };
        self.x.advance(kind, target(from.x, to.x), seconds);
        self.y.advance(kind, target(from.y, to.y), seconds);
        let rotation = target(from.rotation, to.rotation);
        self.rotation.advance(kind, rotation, seconds);
        self.scale
            .advance(kind, target(from.scale, to.scale), seconds);
    }

    /// How solid a leaving card is drawn, down to 0 when it is gone.
    fn fade(&self) -> f32 {
        ((self.scale.value - GONE_SCALE) * FADE).clamp(0.0, 1.0)
    }

    fn drawn(&self, opacity: f32) -> DrawnCard {
        let scale = self.scale.value;
        let size = UiSize::new(
            self.target.slot.width() * scale,
            self.target.slot.height() * scale,
        );
        let min = UiPoint::new(
            self.x.value - size.width * 0.5,
            self.y.value - size.height * 0.5,
        );
        DrawnCard {
            face: self.target.id.face,
            pose: CardPose {
                rect: UiRect::from_min_size(min, size),
                rotation: self.rotation.value,
            },
            scale,
            selected: self.target.selected,
            dimmed: self.target.dimmed,
            opacity,
        }
    }
}

#[cfg(test)]
mod tests;
