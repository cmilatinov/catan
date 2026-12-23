//! The development cards the players played, each shown large over the table for a moment so
//! everyone sees which it was. The rules' events start a reveal, so it only ever shows what
//! already happened and nothing waits for it. The timing and poses are pure, so they are
//! tested without rendering.

use std::collections::VecDeque;

use calyx_engine::ui::{UiPoint, UiRect, UiSize};

use crate::rules::{DevelopmentCard, Event, PlayerId};

use super::animation::{ease, lerp};
use super::hand::{centre, CardPose, CARD_ASPECT, REFERENCE_HEIGHT};

/// How long a card takes to the middle of the table, in seconds.
const ARRIVE_SECONDS: f32 = 0.35;
/// How long a card rests there.
const REST_SECONDS: f32 = 1.7;
/// How long a card rests while others wait for their turn.
const HURRIED_REST_SECONDS: f32 = 0.8;
/// How long a card takes to leave.
const LEAVE_SECONDS: f32 = 0.25;
/// The share of a card's way after which its caption starts to show.
const CAPTION_FROM: f32 = 0.5;

/// A resting card's height and top edge at [`REFERENCE_HEIGHT`]. It sits above the middle of
/// the screen, where a dialog opens, so both can be read.
const CARD_HEIGHT: f32 = 380.0;
const CARD_TOP: f32 = 140.0;
/// How far down the screen a card leaves for, as a share of its height.
const LEAVE_Y: f32 = 0.48;
/// The size a card leaves with, as a share of its size at rest.
const LEAVE_SCALE: f32 = 0.3;

/// A development card someone played.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct Play {
    pub(super) player: PlayerId,
    pub(super) card: DevelopmentCard,
}

impl Play {
    /// The play `event` tells of, if it tells of one.
    pub(super) fn of(event: &Event) -> Option<Self> {
        let (player, card) = match *event {
            Event::KnightPlayed { player, knight } => (player, DevelopmentCard::Knight(knight)),
            Event::RoadBuildingPlayed { player } => (player, DevelopmentCard::RoadBuilding),
            Event::YearOfPlentyPlayed { player, .. } => (player, DevelopmentCard::YearOfPlenty),
            Event::MonopolyPlayed { player, .. } => (player, DevelopmentCard::Monopoly),
            _ => return None,
        };
        Some(Self { player, card })
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Stage {
    Arriving,
    Resting,
    Leaving,
}

/// One played card on its way over the table.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Reveal {
    pub(super) play: Play,
    /// Where the card comes from, if it was in the hand on the screen.
    pub(super) from: Option<CardPose>,
    stage: Stage,
    /// The seconds since the stage began.
    elapsed: f32,
}

impl Reveal {
    fn new(play: Play, from: Option<CardPose>) -> Self {
        Self {
            play,
            from,
            stage: Stage::Arriving,
            elapsed: 0.0,
        }
    }

    /// Moves on by `seconds`, at most into the next stage, so a slow frame never skips a
    /// card. Returns whether the card is still on the screen.
    fn advance(&mut self, seconds: f32, hurried: bool) -> bool {
        self.elapsed += seconds.max(0.0);
        if self.elapsed < self.stage_seconds(hurried) {
            return true;
        }
        self.elapsed = 0.0;
        self.stage = match self.stage {
            Stage::Arriving => Stage::Resting,
            Stage::Resting => Stage::Leaving,
            Stage::Leaving => return false,
        };
        true
    }

    fn stage_seconds(&self, hurried: bool) -> f32 {
        match self.stage {
            Stage::Arriving => ARRIVE_SECONDS,
            Stage::Resting if hurried => HURRIED_REST_SECONDS,
            Stage::Resting => REST_SECONDS,
            Stage::Leaving => LEAVE_SECONDS,
        }
    }

    /// Where the card is drawn in `viewport` after it set out from `from`.
    pub(super) fn pose(&self, viewport: UiRect, from: CardPose) -> CardPose {
        let rest = rest_rect(viewport);
        match self.stage {
            Stage::Arriving => arriving(from, rest, self.elapsed / ARRIVE_SECONDS),
            Stage::Resting => CardPose {
                rect: rest,
                rotation: 0.0,
            },
            Stage::Leaving => leaving(viewport, rest, self.elapsed / LEAVE_SECONDS),
        }
    }

    /// How solid the card is drawn.
    pub(super) fn opacity(&self) -> f32 {
        match self.stage {
            Stage::Leaving => 1.0 - self.elapsed / LEAVE_SECONDS,
            Stage::Arriving | Stage::Resting => 1.0,
        }
    }

    /// How solid the card's caption is drawn.
    pub(super) fn caption_opacity(&self) -> f32 {
        match self.stage {
            Stage::Arriving => {
                let shown = self.elapsed / ARRIVE_SECONDS - CAPTION_FROM;
                (shown / (1.0 - CAPTION_FROM)).max(0.0)
            }
            Stage::Resting | Stage::Leaving => self.opacity(),
        }
    }
}

/// The played cards that are still to be seen, the one on the screen first.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct PlayedCards {
    reveals: VecDeque<Reveal>,
}

impl PlayedCards {
    /// Whether no card is on the screen, so the next one shows at once.
    pub(super) fn is_empty(&self) -> bool {
        self.reveals.is_empty()
    }

    /// Shows `play` after the cards played before it. The card comes from its place `from` in
    /// the hand on the screen, or else from its player's row of the scoreboard.
    pub(super) fn show(&mut self, play: Play, from: Option<CardPose>) {
        self.reveals.push_back(Reveal::new(play, from));
    }

    pub(super) fn advance(&mut self, seconds: f32) {
        let hurried = self.reveals.len() > 1;
        let shown = self.reveals.front_mut();
        if shown.is_some_and(|reveal| !reveal.advance(seconds, hurried)) {
            self.reveals.pop_front();
        }
    }

    /// The card on the screen now.
    pub(super) fn shown(&self) -> Option<&Reveal> {
        self.reveals.front()
    }
}

/// Where a card rests in `viewport`.
pub(super) fn rest_rect(viewport: UiRect) -> UiRect {
    let scale = viewport.height() / REFERENCE_HEIGHT;
    let height = CARD_HEIGHT * scale;
    let size = UiSize::new(height * CARD_ASPECT, height);
    let middle = (viewport.min.x + viewport.max.x) * 0.5;
    let top = viewport.min.y + CARD_TOP * scale;
    UiRect::from_min_size(UiPoint::new(middle - size.width * 0.5, top), size)
}

/// A card `progress` of the way from `from` to `rest`: it slows down as it gets there and
/// grows a little too large before it settles.
fn arriving(from: CardPose, rest: UiRect, progress: f32) -> CardPose {
    let along = ease::out_cubic(progress);
    let (start, end) = (centre(from.rect), centre(rest));
    let at = UiPoint::new(lerp(start.x, end.x, along), lerp(start.y, end.y, along));
    let grown = ease::out_back(progress);
    CardPose {
        rect: centred_at(at, lerp(from.rect.height(), rest.height(), grown)),
        rotation: lerp(from.rotation, 0.0, grown),
    }
}

/// A card `progress` of the way from `rest` down to the table.
fn leaving(viewport: UiRect, rest: UiRect, progress: f32) -> CardPose {
    let along = progress * progress;
    let start = centre(rest);
    let table = viewport.min.y + viewport.height() * LEAVE_Y;
    let at = UiPoint::new(start.x, lerp(start.y, table, along));
    CardPose {
        rect: centred_at(at, rest.height() * lerp(1.0, LEAVE_SCALE, along)),
        rotation: 0.0,
    }
}

/// A card's rect of `height` with its middle at `at`.
fn centred_at(at: UiPoint, height: f32) -> UiRect {
    let size = UiSize::new(height * CARD_ASPECT, height);
    let min = UiPoint::new(at.x - size.width * 0.5, at.y - size.height * 0.5);
    UiRect::from_min_size(min, size)
}

#[cfg(test)]
mod flow_tests;
#[cfg(test)]
mod tests;
