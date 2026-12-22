use calyx_engine::ui::{
    hit_test_path, layout_tree, ElementId, InteractionState, StyleRegistry, Theme, UiSize,
};

use super::*;
use crate::board_view::bank_trade::BankDialog;
use crate::board_view::development::DevelopmentDialog;
use crate::board_view::player_trade::TradeDialog;
use crate::board_view::robber::RobberDialog;
use crate::board_view::screens::{play, Dialogs, TurnView};
use crate::board_view::test_games::after_setup;
use crate::rules::{Event, PlayerId, ResourceCounts};

const ROLL: &str = "catan-roll";

fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1920.0, 1080.0))
}

/// One card of a resource the active player holds, flying to them as if just granted.
fn granted_to_active(state: &GameState) -> Flights {
    let player = state.active_player();
    let resource = crate::rules::Resource::ALL
        .into_iter()
        .find(|&resource| state.player(player).hand.get(resource) > 0)
        .expect("setup paid out some cards");
    let mut flights = Flights::default();
    flights.start(&[Event::ResourceGranted {
        player,
        resource,
        count: 1,
        tile: TileId::from_index(0),
    }]);
    flights
}

/// The play screen's layout with `flights` in the air from `origin`.
fn play_layout(
    state: &GameState,
    seat: LocalSeat,
    flights: &Flights,
    origin: &dyn Fn(TileId) -> Option<UiPoint>,
) -> calyx_engine::ui::LayoutNode {
    let (development, trade, bank, robber) = (
        DevelopmentDialog::default(),
        TradeDialog::default(),
        BankDialog::default(),
        RobberDialog::default(),
    );
    let dialogs = Dialogs {
        development: &development,
        trade: &trade,
        bank: &bank,
        robber: &robber,
    };
    let turn = TurnView {
        seat,
        build: None,
        tumbling: false,
        hovered: None,
        spot: None,
        arriving: ResourceCounts::default(),
        drag: crate::board_view::card_drag::CardDrag::default(),
    };
    let mut ui = UiArena::default();
    let view = FlightView { flights, origin };
    let root = play(&mut ui, viewport(), state, turn, dialogs, view);
    layout_tree(
        &ui,
        root,
        viewport(),
        &Theme::default(),
        &StyleRegistry::default(),
        &InteractionState::default(),
    )
}

#[test]
fn a_click_on_the_phase_button_reaches_it_while_a_card_flies_over_it() {
    let state = after_setup(7);
    let flights = granted_to_active(&state);
    let button = play_layout(&state, LocalSeat::HotSeat, &flights, &|_| None)
        .find(&ElementId::new(ROLL))
        .map(|node| node.rect)
        .expect("the roll button before the roll");
    let under = UiPoint::new(
        (button.min.x + button.max.x) * 0.5,
        (button.min.y + button.max.y) * 0.5,
    );
    let origin = move |_| Some(under);
    let view = FlightView {
        flights: &flights,
        origin: &origin,
    };
    let flying = flying_cards(viewport(), &state, LocalSeat::HotSeat, view);
    assert!(
        flying.cards.iter().any(|card| card.rect.contains(under)),
        "a card is in the air over the button"
    );
    let path = hit_test_path(
        &play_layout(&state, LocalSeat::HotSeat, &flights, &origin),
        under,
    );
    assert_eq!(
        path.and_then(|path| path.last().cloned()),
        Some(ElementId::new(ROLL))
    );
}

#[test]
fn a_card_flying_to_the_player_at_the_screen_lands_on_its_place_in_the_hand() {
    let state = after_setup(7);
    let active = state.active_player();
    let flights = granted_to_active(&state);
    let origin = |_| Some(UiPoint::new(960.0, 300.0));
    let view = FlightView {
        flights: &flights,
        origin: &origin,
    };
    let flight = *flights.airborne().next().unwrap();
    let hand = hand_layout(&state, LocalSeat::HotSeat, viewport(), None);
    let landing_card = flights.landing_card(&flight, &state.player(active).hand);
    let slot = hand
        .cards
        .iter()
        .find(|card| card.id == landing_card)
        .map(|card| card.slot)
        .expect("the granted card is in the hand");
    let pose = landing(
        viewport(),
        &state,
        view.flights,
        at_screen(&state, &hand),
        &flight,
    );
    assert_eq!(pose.rect, slot);
}

#[test]
fn a_card_flying_to_another_player_lands_on_their_scoreboard_row() {
    let state = after_setup(7);
    let other = PlayerId::from_index((state.active_player().index() + 1) % 3);
    let mut flights = Flights::default();
    flights.start(&[Event::ResourceGranted {
        player: other,
        resource: crate::rules::Resource::Stone,
        count: 1,
        tile: TileId::from_index(0),
    }]);
    let flight = *flights.airborne().next().unwrap();
    let hand = hand_layout(&state, LocalSeat::HotSeat, viewport(), None);
    let pose = landing(
        viewport(),
        &state,
        &flights,
        at_screen(&state, &hand),
        &flight,
    );
    assert_eq!(pose.rect, landing_card(viewport(), other));
    assert_eq!(pose.rotation, 0.0);
}

/// `hand` as the active player's on a shared screen.
fn at_screen<'a>(state: &GameState, hand: &'a HandLayout) -> HandAtScreen<'a> {
    HandAtScreen {
        player: state.active_player(),
        hand,
    }
}

#[test]
fn an_own_screen_takes_no_turn_clicks_while_others_choose() {
    let state = after_setup(7);
    let active = state.active_player();
    let other = PlayerId::from_index((active.index() + 1) % 3);
    let roll = |seat| {
        play_layout(&state, seat, &Flights::default(), &|_| None)
            .find(&ElementId::new(ROLL))
            .is_some()
    };
    assert!(roll(LocalSeat::Fixed(active)));
    assert!(!roll(LocalSeat::Fixed(other)));
}
