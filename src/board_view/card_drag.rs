//! Dragging a card of the hand, to another place in it or up over the table to play it. The
//! player presses on a card, drags it and lets go. A press let go where it was made is a
//! click. A card dropped springs into its place in the hand, and a development card let go
//! far enough above where it was picked up is offered to the rules instead.
//!
//! This is pure state over pointer positions, so the thresholds and the lean are tested
//! without input or rendering.

use calyx_engine::ui::UiPoint;

use super::hand::{CardId, HeldCard, REFERENCE_HEIGHT};
use super::hand_order::KeptCards;

/// How far above where it was picked up a card is let go to play it, as a share of the
/// viewport's height.
const PLAY_RISE: f32 = 0.16;
/// How far the pointer moves with the button down before the press is a drag, as a share of
/// the viewport's height.
const DRAG_DISTANCE: f32 = 0.01;
/// The share of the sideways distance between the pointer and the card's centre that is
/// left while the card is held.
const GRIP: f32 = 0.4;
/// The most a held card leans, in radians.
const MAX_LEAN: f32 = 22.0 * std::f32::consts::PI / 180.0;
/// The sideways speed that leans a held card the most, in pixels a second at the
/// reference height.
const MAX_LEAN_SPEED: f32 = 750.0;
/// How fast the lean follows the speed, per second.
const LEAN_RATE: f32 = 14.0;

/// How the player let go of a card.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) enum Release {
    /// The pointer never left the spot it pressed.
    Clicked(CardId),
    /// The card was dragged and dropped here.
    Dropped(HeldCard),
}

/// The card being pressed or dragged, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct CardDrag {
    held: Option<Drag>,
}

/// A card pressed at `from` and now under the pointer at `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    card: CardId,
    from: UiPoint,
    at: UiPoint,
    /// Whether the pointer moved far enough to pick the card up.
    lifted: bool,
    /// How far right of the pointer the card's centre is held.
    grip: f32,
    /// The clockwise lean, in radians.
    lean: f32,
    /// The pointer's x when the lean was last brought up to date.
    leaned_at: f32,
}

impl Drag {
    fn held(&self) -> HeldCard {
        HeldCard {
            id: self.card,
            centre: UiPoint::new(self.at.x + self.grip, self.at.y),
            lean: self.lean,
        }
    }
}

impl CardDrag {
    /// Presses on `card`, whose centre is at `centre_x`, with the pointer at `at`.
    pub(super) fn grab(&mut self, card: CardId, centre_x: f32, at: UiPoint) {
        self.held = Some(Drag {
            card,
            from: at,
            at,
            lifted: false,
            grip: (centre_x - at.x) * GRIP,
            lean: 0.0,
            leaned_at: at.x,
        });
    }

    /// Moves the held card with the pointer, now at `at` in a viewport `viewport_height`
    /// high.
    pub(super) fn follow(&mut self, at: UiPoint, viewport_height: f32) {
        if let Some(drag) = &mut self.held {
            drag.at = at;
            let moved = (at.x - drag.from.x).hypot(at.y - drag.from.y);
            drag.lifted |= moved > DRAG_DISTANCE * viewport_height;
        }
    }

    /// Goes on with the held card under its new id after the hand changed, or drops it if it
    /// left the hand.
    pub(super) fn keep(&mut self, kept: &KeptCards) {
        self.held = self.held.and_then(|drag| {
            let card = kept.now(drag.card)?;
            Some(Drag { card, ..drag })
        });
    }

    /// Leans the held card with how fast the pointer moved sideways over the last
    /// `seconds` in a viewport `viewport_height` high.
    pub(super) fn sway(&mut self, seconds: f32, viewport_height: f32) {
        let Some(drag) = &mut self.held else {
            return;
        };
        if seconds <= 0.0 {
            return;
        }
        let scale = viewport_height / REFERENCE_HEIGHT;
        let speed = (drag.at.x - drag.leaned_at) / (seconds * scale);
        let target = speed / MAX_LEAN_SPEED * MAX_LEAN;
        let lean = target + (drag.lean - target) * (-LEAN_RATE * seconds).exp();
        drag.lean = lean.clamp(-MAX_LEAN, MAX_LEAN);
        drag.leaned_at = drag.at.x;
    }

    /// Whether the card is held far enough up to play it, in a viewport `viewport_height`
    /// high.
    pub(super) fn raised(&self, viewport_height: f32) -> bool {
        self.held
            .is_some_and(|drag| drag.from.y - drag.at.y >= PLAY_RISE * viewport_height)
    }

    /// Lets go of the card.
    pub(super) fn release(&mut self) -> Option<Release> {
        let drag = self.held.take()?;
        Some(if drag.lifted {
            Release::Dropped(drag.held())
        } else {
            Release::Clicked(drag.card)
        })
    }

    /// The card the player dragged off its place and how they hold it.
    pub(super) fn held(&self) -> Option<HeldCard> {
        let drag = self.held.as_ref().filter(|drag| drag.lifted)?;
        Some(drag.held())
    }

    /// The card under the pressed pointer, dragged or not. The pointer belongs to it until it
    /// is let go.
    pub(super) fn pressed(&self) -> Option<CardId> {
        self.held.map(|drag| drag.card)
    }
}

#[cfg(test)]
mod tests;
