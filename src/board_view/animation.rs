//! The board's eased animations: produced cards flying from their tile to the player who
//! got them, and pieces dropping into place. They are driven by the rules' events and
//! only ever show what already happened, so nothing waits for them: input goes on while
//! they play. The tweens and poses are pure, so they are tested without rendering.

use calyx_engine::math::Transform;
use calyx_engine::render::Camera;
use calyx_engine::ui::{UiPoint, UiRect, UiSize};
use nalgebra_glm::{vec4, Vec3};

use crate::rules::{Event, PlayerId, Resource, ResourceCounts, TileId};

use super::hand::{CardFace, CardId};

/// How long a card takes from its tile to its receiver, in seconds.
const FLIGHT_SECONDS: f32 = 0.8;
/// The time between the take-offs of the cards of one roll, in seconds.
const FLIGHT_STAGGER: f32 = 0.12;
/// How high a flight arcs above the straight line, as a share of its length.
const FLIGHT_ARC: f32 = 0.18;
/// The tilt a card takes off with, in radians clockwise.
const TAKE_OFF_TILT: f32 = -0.5;
/// The size a card takes off with, as a share of the size it lands with in the hand.
const TAKE_OFF_SCALE: f32 = 0.45;
/// How long a piece takes to drop into place, in seconds.
const DROP_SECONDS: f32 = 0.45;
/// How far above its spot a piece starts its drop, in board units.
const DROP_HEIGHT: f32 = 0.9;

/// Easing curves over a progress from 0 to 1.
pub(super) mod ease {
    /// Fast, then slowing to a stop.
    pub(in super::super) fn out_cubic(progress: f32) -> f32 {
        let rest = 1.0 - progress.clamp(0.0, 1.0);
        1.0 - rest * rest * rest
    }

    /// Slow, fast through the middle, slow again at the end.
    pub(in super::super) fn in_out_cubic(progress: f32) -> f32 {
        let progress = progress.clamp(0.0, 1.0);
        if progress < 0.5 {
            4.0 * progress * progress * progress
        } else {
            let rest = 2.0 - 2.0 * progress;
            1.0 - rest * rest * rest * 0.5
        }
    }

    /// Falling under gravity, then two small bounces before it settles.
    pub(in super::super) fn out_bounce(progress: f32) -> f32 {
        const STRENGTH: f32 = 7.5625;
        const SPAN: f32 = 2.75;
        let progress = progress.clamp(0.0, 1.0);
        let bounce = |offset: f32, floor: f32| {
            let along = progress - offset / SPAN;
            STRENGTH * along * along + floor
        };
        if progress < 1.0 / SPAN {
            STRENGTH * progress * progress
        } else if progress < 2.0 / SPAN {
            bounce(1.5, 0.75)
        } else if progress < 2.5 / SPAN {
            bounce(2.25, 0.9375)
        } else {
            bounce(2.625, 0.984375)
        }
    }
}

/// Time through an animation that may wait before it starts.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Tween {
    delay: f32,
    duration: f32,
    elapsed: f32,
}

impl Tween {
    pub(super) fn new(duration: f32) -> Self {
        Self::delayed(0.0, duration)
    }

    /// A tween that starts `delay` seconds from now.
    pub(super) fn delayed(delay: f32, duration: f32) -> Self {
        Self {
            delay,
            duration,
            elapsed: 0.0,
        }
    }

    pub(super) fn advance(&mut self, seconds: f32) {
        self.elapsed += seconds.max(0.0);
    }

    pub(super) fn started(&self) -> bool {
        self.elapsed >= self.delay
    }

    /// How far through the animation it is, from 0 until it starts to 1 once done.
    pub(super) fn progress(&self) -> f32 {
        if self.duration <= 0.0 {
            return if self.started() { 1.0 } else { 0.0 };
        }
        ((self.elapsed - self.delay) / self.duration).clamp(0.0, 1.0)
    }

    pub(super) fn finished(&self) -> bool {
        self.elapsed >= self.delay + self.duration
    }
}

/// One produced card on its way from its tile to its receiver.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Flight {
    pub(super) resource: Resource,
    pub(super) receiver: PlayerId,
    pub(super) tile: TileId,
    pub(super) tween: Tween,
}

/// Where a flying card lands: the fanned hand when its receiver is the player at the
/// screen, their scoreboard row otherwise.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Destination {
    Hand,
    Scoreboard,
}

impl Flight {
    /// Where this card lands while `active` holds the screen.
    pub(super) fn destination(&self, active: PlayerId) -> Destination {
        if self.receiver == active {
            Destination::Hand
        } else {
            Destination::Scoreboard
        }
    }
}

/// Every card in the air, in take-off order.
#[derive(Clone, Debug, Default, PartialEq)]
pub(super) struct Flights {
    flights: Vec<Flight>,
}

impl Flights {
    /// Sends one card flying for each card the bank paid out in `events`, one after the
    /// other.
    pub(super) fn start(&mut self, events: &[Event]) {
        let mut waiting = self.flights.iter().filter(|f| !f.tween.started()).count();
        for event in events {
            let Event::ResourceGranted {
                player,
                resource,
                count,
                tile,
            } = *event
            else {
                continue;
            };
            for _ in 0..count {
                let delay = FLIGHT_STAGGER * waiting as f32;
                self.flights.push(Flight {
                    resource,
                    receiver: player,
                    tile,
                    tween: Tween::delayed(delay, FLIGHT_SECONDS),
                });
                waiting += 1;
            }
        }
    }

    /// Moves every card `seconds` on, and drops the ones that landed.
    pub(super) fn advance(&mut self, seconds: f32) {
        for flight in &mut self.flights {
            flight.tween.advance(seconds);
        }
        self.flights.retain(|flight| !flight.tween.finished());
    }

    /// The cards that took off and have not landed, in take-off order.
    pub(super) fn airborne(&self) -> impl Iterator<Item = &Flight> {
        self.flights.iter().filter(|flight| flight.tween.started())
    }

    /// The cards still on their way to `receiver`, waiting to take off or in the air. The
    /// hand and scoreboard leave them out until they land.
    pub(super) fn arriving(&self, receiver: PlayerId) -> ResourceCounts {
        let mut counts = ResourceCounts::default();
        for flight in self.flights.iter().filter(|f| f.receiver == receiver) {
            counts.add(flight.resource, 1);
        }
        counts
    }

    /// The hand card `flight` lands on: the copies of its resource still on their way
    /// take the last places of that resource in the hand, in take-off order.
    pub(super) fn landing_card(&self, flight: &Flight, hand: &ResourceCounts) -> CardId {
        let same = |other: &&Flight| {
            other.receiver == flight.receiver && other.resource == flight.resource
        };
        let ahead = self
            .flights
            .iter()
            .filter(same)
            .take_while(|other| *other != flight)
            .count() as u32;
        let arriving = self.flights.iter().filter(same).count() as u32;
        CardId {
            face: CardFace::Resource(flight.resource),
            copy: hand.get(flight.resource).saturating_sub(arriving) + ahead,
        }
    }
}

/// Whether `card` of a hand holding `hand` is still on its way, so the hand does not
/// draw it yet.
pub(super) fn in_flight(card: CardId, hand: &ResourceCounts, arriving: &ResourceCounts) -> bool {
    match card.face {
        CardFace::Resource(resource) => {
            card.copy >= hand.get(resource).saturating_sub(arriving.get(resource))
        }
        CardFace::Development(_) => false,
    }
}

/// Where a card is drawn: its rect and its clockwise tilt about its centre.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct CardPose {
    pub(super) rect: UiRect,
    pub(super) rotation: f32,
}

/// Where a card flying from `from` to land as `landing` is `progress` of the way: it
/// takes off small and tilted, arcs up over the straight line and grows into the place
/// it lands on.
pub(super) fn flight_pose(from: UiPoint, landing: CardPose, progress: f32) -> CardPose {
    if progress >= 1.0 {
        return landing;
    }
    let eased = ease::in_out_cubic(progress);
    let to = centre(landing.rect);
    let length = ((to.x - from.x).powi(2) + (to.y - from.y).powi(2)).sqrt();
    let arc = FLIGHT_ARC * length * 4.0 * eased * (1.0 - eased);
    let at = UiPoint::new(lerp(from.x, to.x, eased), lerp(from.y, to.y, eased) - arc);
    let size = landing.rect.size();
    let scale = lerp(TAKE_OFF_SCALE, 1.0, eased);
    let size = UiSize::new(size.width * scale, size.height * scale);
    CardPose {
        rect: UiRect::from_min_size(
            UiPoint::new(at.x - size.width * 0.5, at.y - size.height * 0.5),
            size,
        ),
        rotation: lerp(TAKE_OFF_TILT, landing.rotation, eased),
    }
}

/// A piece dropping onto its spot.
#[derive(Clone, Copy, Debug)]
pub(super) struct PieceDrop {
    /// Where the piece comes to rest.
    pub(super) rest: Transform,
    pub(super) tween: Tween,
}

impl PieceDrop {
    pub(super) fn new(rest: Transform) -> Self {
        Self {
            rest,
            tween: Tween::new(DROP_SECONDS),
        }
    }

    /// The piece's transform now: above its spot, falling, then bouncing to rest on it.
    pub(super) fn pose(&self) -> Transform {
        let mut pose = self.rest;
        pose.position.y += DROP_HEIGHT * (1.0 - ease::out_bounce(self.tween.progress()));
        pose
    }
}

/// The HUD point `world` is drawn at in a `viewport` seen through `camera` placed at
/// `camera_transform`, or `None` behind the camera.
pub(super) fn screen_point(
    camera: &Camera,
    camera_transform: &Transform,
    world: Vec3,
    viewport: UiSize,
) -> Option<UiPoint> {
    let clip = camera.projection
        * camera_transform.inverse_matrix()
        * vec4(world.x, world.y, world.z, 1.0);
    if clip.w <= f32::EPSILON {
        return None;
    }
    Some(UiPoint::new(
        (clip.x / clip.w * 0.5 + 0.5) * viewport.width,
        (0.5 - clip.y / clip.w * 0.5) * viewport.height,
    ))
}

fn lerp(from: f32, to: f32, progress: f32) -> f32 {
    from + (to - from) * progress
}

fn centre(rect: UiRect) -> UiPoint {
    UiPoint::new(
        (rect.min.x + rect.max.x) * 0.5,
        (rect.min.y + rect.max.y) * 0.5,
    )
}

#[cfg(test)]
mod tests;
