use calyx_engine::ui::{
    hit_test_path, layout_tree, ElementId, InteractionState, StyleRegistry, Theme, UiSize,
};

use super::*;
use crate::board_view::bank_trade::BankDialog;
use crate::board_view::chat::Chat;
use crate::board_view::development::DevelopmentDialog;
use crate::board_view::hand_motion::ShownHand;
use crate::board_view::local_seat::LocalSeat;
use crate::board_view::player_trade::TradeDialog;
use crate::board_view::robber::RobberDialog;
use crate::board_view::screens::turn::hand_layout;
use crate::board_view::screens::{play, Dialogs, TurnView};
use crate::board_view::test_games::after_setup;
use crate::rules::{Event, PlayerId};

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
    let hand = hand_on_screen(state, seat);
    let turn = TurnView {
        seat,
        build: None,
        tumbling: false,
        spot: None,
        chart: false,
        chat: &Chat::default(),
        hand: &hand,
    };
    let mut ui = UiArena::default();
    let view = FlightView { flights, origin };
    let root = play(&mut ui, viewport(), state, turn, dialogs, view, None);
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
    let hand = hand_on_screen(&state, LocalSeat::HotSeat);
    let flying = flying_cards(viewport(), &state, &hand, view);
    assert!(
        flying.iter().any(|card| card.pose.rect.contains(under)),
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
    let flight = *flights.airborne().next().unwrap();
    let layout = hand_layout(&state, LocalSeat::HotSeat, viewport(), None);
    let landing_card = flights.landing_card(&flight, &state.player(active).hand);
    let slot = layout
        .cards
        .iter()
        .find(|card| card.id == landing_card)
        .map(|card| card.slot)
        .expect("the granted card is in the hand");
    let hand = hand_on_screen(&state, LocalSeat::HotSeat);
    let pose = landing(viewport(), &state, &flights, &hand, &flight);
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
    let hand = hand_on_screen(&state, LocalSeat::HotSeat);
    let pose = landing(viewport(), &state, &flights, &hand, &flight);
    assert_eq!(pose.rect, landing_card(viewport(), &state, other));
    assert_eq!(pose.rotation, 0.0);
}

/// The hand of the player at `seat`, at rest on the screen.
fn hand_on_screen(state: &GameState, seat: LocalSeat) -> HandMotion {
    let shown = ShownHand {
        player: seat.player(state),
        layout: hand_layout(state, seat, viewport(), None),
    };
    let mut hand = HandMotion::default();
    hand.show(shown, viewport(), Vec::new());
    hand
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
