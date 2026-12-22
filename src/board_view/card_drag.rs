//! Dragging a development card up out of the hand to play it. The player presses on a
//! card, drags it and lets go: let go far enough above where it was picked up, the card
//! is offered to the rules. A card dropped short or refused belongs to the hand again,
//! which springs it back into its slot.
//!
//! This is pure state over pointer positions, so the threshold and the lean are tested
//! without input or rendering.

use calyx_engine::ui::UiPoint;

use super::hand::{CardId, HeldCard, REFERENCE_HEIGHT};

/// How far above where it was picked up a card is let go to play it, as a share of the
/// viewport's height.
const PLAY_RISE: f32 = 0.16;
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

/// The card being dragged, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct CardDrag {
    held: Option<Drag>,
}

/// A card picked up at `from` and now under the pointer at `at`.
#[derive(Clone, Copy, Debug, PartialEq)]
struct Drag {
    card: CardId,
    from: UiPoint,
    at: UiPoint,
    /// How far right of the pointer the card's centre is held.
    grip: f32,
    /// The clockwise lean, in radians.
    lean: f32,
    /// The pointer's x when the lean was last brought up to date.
    leaned_at: f32,
}

impl CardDrag {
    /// Picks `card`, whose centre is at `centre_x`, up with the pointer at `at`.
    pub(super) fn grab(&mut self, card: CardId, centre_x: f32, at: UiPoint) {
        self.held = Some(Drag {
            card,
            from: at,
            at,
            grip: (centre_x - at.x) * GRIP,
            lean: 0.0,
            leaned_at: at.x,
        });
    }

    /// Moves the held card with the pointer, now at `at`.
    pub(super) fn follow(&mut self, at: UiPoint) {
        if let Some(drag) = &mut self.held {
            drag.at = at;
        }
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

    /// Lets go of the held card in a viewport `viewport_height` high, and returns it for
    /// the caller to play when it was let go far enough up.
    pub(super) fn release(&mut self, viewport_height: f32) -> Option<CardId> {
        let drag = self.held.take()?;
        let rise = drag.from.y - drag.at.y;
        (rise >= PLAY_RISE * viewport_height).then_some(drag.card)
    }

    /// The card in the player's hand and how they hold it.
    pub(super) fn held(&self) -> Option<HeldCard> {
        self.held.map(|drag| HeldCard {
            id: drag.card,
            centre: UiPoint::new(drag.at.x + drag.grip, drag.at.y),
            lean: drag.lean,
        })
    }

    /// Whether the player holds a card, so the pointer belongs to the drag.
    pub(super) fn holding(&self) -> bool {
        self.held.is_some()
    }
}

#[cfg(test)]
mod tests;
