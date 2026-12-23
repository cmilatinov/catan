//! The produced cards in the air, drawn over the whole play screen: each flies from its
//! tile to the hand when its receiver holds the screen, and to their scoreboard row
//! otherwise. The layer takes no pointer events, so clicks go through to what is under it.

use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::{GameState, TileId};

use super::super::animation::{flight_pose, Flight, Flights};
use super::super::hand::{CardFace, CardPose, DrawnCard};
use super::super::hand_motion::HandMotion;
use super::hand_view;
use super::scoreboard::landing_card;

/// The cards in the air and where their tiles are on screen.
#[derive(Clone, Copy)]
pub(in super::super) struct FlightView<'a> {
    pub(in super::super) flights: &'a Flights,
    /// Where a tile's centre is drawn, while the camera sees it.
    pub(in super::super) origin: &'a dyn Fn(TileId) -> Option<UiPoint>,
}

/// Where each card in the air is drawn now, in take-off order.
pub(super) fn flying_cards(
    viewport: UiRect,
    state: &GameState,
    hand: &HandMotion,
    view: FlightView,
) -> Vec<DrawnCard> {
    view.flights
        .airborne()
        .filter_map(|flight| {
            let from = (view.origin)(flight.tile)?;
            let landing = landing(viewport, state, view.flights, hand, flight);
            let pose = flight_pose(from, landing, flight.tween.progress());
            Some(drawn(flight, pose, landing))
        })
        .collect()
}

/// The layer of flying cards, drawn like the hand's cards.
pub(super) fn layer(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    hand: &HandMotion,
    view: FlightView,
) -> UiNodeHandle {
    hand_view::hand(ui, viewport, &flying_cards(viewport, state, hand, view))
}

/// Where `flight` lands: its place in its receiver's hand while that is on the screen, or a
/// small card on their scoreboard row.
fn landing(
    viewport: UiRect,
    state: &GameState,
    flights: &Flights,
    hand: &HandMotion,
    flight: &Flight,
) -> CardPose {
    let card = flights.landing_card(flight, &state.player(flight.receiver).hand);
    hand.place(flight.receiver, card).unwrap_or(CardPose {
        rect: landing_card(viewport, state, flight.receiver),
        rotation: 0.0,
    })
}

fn drawn(flight: &Flight, pose: CardPose, landing: CardPose) -> DrawnCard {
    DrawnCard {
        face: CardFace::Resource(flight.resource),
        pose,
        scale: pose.rect.height() / landing.rect.height(),
        selected: false,
        dimmed: false,
        opacity: 1.0,
    }
}

#[cfg(test)]
mod tests;
