//! Dragging a development card up out of the hand to play it. The player presses on a
//! card, drags it and lets go: let go far enough above where it was picked up, the card
//! is offered to the rules, and a card dropped short or refused falls back into the hand.
//!
//! This is pure state over pointer positions, so the threshold and the fall back are
//! tested without input or rendering.

use calyx_engine::ui::UiPoint;

use super::hand::{CardId, DragOffset};

/// How far above where it was picked up a card is let go to play it, as a share of the
/// viewport's height.
const PLAY_RISE: f32 = 0.16;
/// How long a card dropped short or refused takes to fall back into its slot, in seconds.
const FALL_BACK_SECONDS: f32 = 0.25;

/// The card being dragged or falling back, if any.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct CardDrag {
    state: DragState,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
enum DragState {
    #[default]
    Idle,
    /// The player holds `card`, picked up at `from` and now under the pointer at `at`.
    Held {
        card: CardId,
        from: UiPoint,
        at: UiPoint,
    },
    /// `card` was let go `offset` from its slot and eases back, `elapsed` seconds in.
    Falling {
        card: CardId,
        offset: DragOffset,
        elapsed: f32,
    },
}

impl CardDrag {
    /// Picks `card` up with the pointer at `at`.
    pub(super) fn grab(&mut self, card: CardId, at: UiPoint) {
        self.state = DragState::Held { card, from: at, at };
    }

    /// Moves the held card with the pointer, now at `at`.
    pub(super) fn follow(&mut self, at: UiPoint) {
        if let DragState::Held { card, from, .. } = self.state {
            self.state = DragState::Held { card, from, at };
        }
    }

    /// Lets go of the held card in a viewport `viewport_height` high. A card let go far
    /// enough up is returned for the caller to play, and stays where it was let go until
    /// [`Self::played`] or [`Self::refused`]; one dropped short falls back.
    pub(super) fn release(&mut self, viewport_height: f32) -> Option<CardId> {
        let DragState::Held { card, from, at } = self.state else {
            return None;
        };
        if from.y - at.y >= PLAY_RISE * viewport_height {
            return Some(card);
        }
        self.refused();
        None
    }

    /// The rules took the card let go, so it leaves the hand.
    pub(super) fn played(&mut self) {
        self.state = DragState::Idle;
    }

    /// The rules refused the card let go, so it falls back from where it was let go.
    pub(super) fn refused(&mut self) {
        if let DragState::Held { card, .. } = self.state {
            let offset = self.offset(card).unwrap_or_default();
            self.state = DragState::Falling {
                card,
                offset,
                elapsed: 0.0,
            };
        }
    }

    /// Moves a falling card on by `seconds`, and forgets it once it is back in its slot.
    pub(super) fn advance(&mut self, seconds: f32) {
        if let DragState::Falling {
            card,
            offset,
            elapsed,
        } = self.state
        {
            let elapsed = elapsed + seconds;
            self.state = if elapsed >= FALL_BACK_SECONDS {
                DragState::Idle
            } else {
                DragState::Falling {
                    card,
                    offset,
                    elapsed,
                }
            };
        }
    }

    /// The card held or falling back, which the hand draws raised.
    pub(super) fn card(&self) -> Option<CardId> {
        match self.state {
            DragState::Idle => None,
            DragState::Held { card, .. } | DragState::Falling { card, .. } => Some(card),
        }
    }

    /// Whether the player holds a card, so the pointer belongs to the drag.
    pub(super) fn holding(&self) -> bool {
        matches!(self.state, DragState::Held { .. })
    }

    /// How far `card` is drawn from where the hand would draw it: with the pointer while
    /// held, easing back to nothing while it falls.
    pub(super) fn offset(&self, card: CardId) -> Option<DragOffset> {
        match self.state {
            DragState::Held {
                card: held,
                from,
                at,
            } if held == card => Some(DragOffset {
                x: at.x - from.x,
                y: at.y - from.y,
            }),
            DragState::Falling {
                card: falling,
                offset,
                elapsed,
            } if falling == card => {
                let left = 1.0 - (elapsed / FALL_BACK_SECONDS).clamp(0.0, 1.0);
                let eased = left * left * (3.0 - 2.0 * left);
                Some(DragOffset {
                    x: offset.x * eased,
                    y: offset.y * eased,
                })
            }
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests;
