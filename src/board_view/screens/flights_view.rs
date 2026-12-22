//! The produced cards in the air, drawn over the whole play screen: each flies from its
//! tile to the hand when its receiver holds the screen, and to their scoreboard row
//! otherwise. The layer takes no pointer events, so clicks go through to what is under it.

use calyx_engine::ui::{UiArena, UiNodeHandle, UiPoint, UiRect};

use crate::rules::{GameState, PlayerId, TileId};

use super::super::animation::{flight_pose, CardPose, Destination, Flight, Flights};
use super::super::hand::{CardFace, CardId, CardPlacement, HandLayout};
use super::super::local_seat::LocalSeat;
use super::scoreboard::landing_card;
use super::{hand_layout, hand_view};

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
    seat: LocalSeat,
    view: FlightView,
) -> HandLayout {
    let hand = hand_layout(state, seat, viewport, None);
    let at_screen = HandAtScreen {
        player: seat.player(state),
        hand: &hand,
    };
    let cards = view
        .flights
        .airborne()
        .filter_map(|flight| {
            let from = (view.origin)(flight.tile)?;
            let landing = landing(viewport, state, view.flights, at_screen, flight);
            let pose = flight_pose(from, landing, flight.tween.progress());
            Some(placement(flight, pose))
        })
        .collect();
    HandLayout { cards }
}

/// The layer of flying cards, drawn like the hand's cards.
pub(super) fn layer(
    ui: &mut UiArena,
    viewport: UiRect,
    state: &GameState,
    seat: LocalSeat,
    view: FlightView,
) -> UiNodeHandle {
    hand_view::hand(ui, viewport, &flying_cards(viewport, state, seat, view))
}

/// The hand on the screen and whose it is.
#[derive(Clone, Copy)]
struct HandAtScreen<'a> {
    player: PlayerId,
    hand: &'a HandLayout,
}

/// Where `flight` lands: its place in the hand of the player at the screen, or a small
/// card on its receiver's scoreboard row.
fn landing(
    viewport: UiRect,
    state: &GameState,
    flights: &Flights,
    at_screen: HandAtScreen<'_>,
    flight: &Flight,
) -> CardPose {
    let in_hand = match flight.destination(at_screen.player) {
        Destination::Hand => {
            let card = flights.landing_card(flight, &state.player(flight.receiver).hand);
            at_screen.hand.cards.iter().find(|placed| placed.id == card)
        }
        Destination::Scoreboard => None,
    };
    match in_hand {
        Some(placed) => CardPose {
            rect: placed.slot,
            rotation: placed.rotation,
        },
        None => CardPose {
            rect: landing_card(viewport, flight.receiver),
            rotation: 0.0,
        },
    }
}

fn placement(flight: &Flight, pose: CardPose) -> CardPlacement {
    CardPlacement {
        id: CardId {
            face: CardFace::Resource(flight.resource),
            copy: 0,
        },
        slot: pose.rect,
        rect: pose.rect,
        rotation: pose.rotation,
        lift: 0.0,
        hovered: false,
        selected: false,
        dimmed: false,
    }
}

#[cfg(test)]
mod tests;
