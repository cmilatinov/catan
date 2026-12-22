//! Discards on a 7 made with the pointer on the whole table.

use egui::Pos2;

use super::tests::{discarding_game, two_discarders_game};
use super::*;
use crate::board_view::hand;
use crate::board_view::moves::Move;
use crate::board_view::test_table::Table;
use crate::board_view::BoardSession;
use crate::rules::ResourceCounts;
use calyx_engine::ui::{UiPoint, UiSize};

/// The table's screen, as [`Table`] shows it.
fn viewport() -> UiRect {
    UiRect::from_min_size(UiPoint::ZERO, UiSize::new(1280.0, 720.0))
}

/// A table on which `state` is played at `seat`.
fn table_of(state: GameState, seat: LocalSeat) -> Table {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.step_until_the_game();
    session(&mut table, |session| {
        session.state = state;
        session.seat = seat;
    });
    table.step();
    table
}

fn session<R>(table: &mut Table, write: impl FnOnce(&mut BoardSession) -> R) -> R {
    table.write(|board| write(board.session.as_mut().expect("a game on the table")))
}

/// The discarding hand's layout, if one is open.
fn layout(table: &mut Table) -> Option<hand::HandLayout> {
    session(table, |session| {
        let dialog = session.robber.dialog();
        match dialog.hand(&session.state, session.seat, viewport())? {
            DialogHand::Shown(shown) => Some(shown.layout),
            DialogHand::Covered => None,
        }
    })
}

/// Clicks the card at `index` near its left edge, where no other card covers it.
fn click_card(table: &mut Table, index: usize) {
    let card = layout(table).expect("an open hand").cards[index];
    let middle = hand::centre(card.slot);
    table.press_at(Pos2::new(card.slot.min.x + 8.0, middle.y));
}

/// How many cards of the open hand are picked.
fn picked(table: &mut Table) -> u32 {
    let layout = layout(table).expect("an open hand");
    layout.cards.iter().filter(|card| card.selected).count() as u32
}

/// The first cards `player` owes, resource by resource.
fn first_cards(state: &GameState, player: PlayerId) -> ResourceCounts {
    let mut owed = state.cards_to_discard(player);
    let mut cards = ResourceCounts::default();
    for resource in Resource::ALL {
        let take = state.player(player).hand.get(resource).min(owed);
        cards.add(resource, take);
        owed -= take;
    }
    cards
}

#[test]
fn a_shared_screen_discards_by_clicking_the_hand_and_the_action_button() {
    let state = discarding_game();
    let player = state.discarding_players()[0];
    let owed = state.cards_to_discard(player);
    let held = state.player(player).hand.total();
    let mut table = table_of(state, LocalSeat::HotSeat);
    let confirm = RobberClick::Confirm.id();
    let prompt = format!("You must discard {owed} cards");
    assert!(
        layout(&mut table).is_none(),
        "the hand waits for its player"
    );
    assert!(!table.texts().contains(&prompt));

    table.click(&RobberClick::Reveal.id());
    assert!(table.texts().contains(&prompt));
    assert!(table.texts().contains(&"Pick or put back".to_owned()));
    for index in 0..owed as usize {
        assert!(table.centre_of(&confirm).is_none(), "{index} is too few");
        click_card(&mut table, index);
    }
    assert_eq!(picked(&mut table), owed);
    click_card(&mut table, 0);
    assert_eq!(picked(&mut table), owed - 1);
    assert!(table.centre_of(&confirm).is_none());
    click_card(&mut table, 0);
    table.click(&confirm);
    let after = table.game().expect("a game on the table");
    assert_eq!(after.player(player).hand.total(), held - owed);
}

#[test]
fn an_own_screen_asks_its_player_and_then_names_who_the_game_waits_for() {
    let state = two_discarders_game();
    let (first, second) = (state.discarding_players()[0], state.discarding_players()[1]);
    let mut table = table_of(state.clone(), LocalSeat::Fixed(first));
    let asked = |table: &Table| {
        let texts = table.texts();
        texts
            .iter()
            .any(|text| text.starts_with("You must discard"))
    };
    assert!(layout(&mut table).is_some(), "the hand is open at once");
    assert!(asked(&table));

    let discard = Action::discard(first, first_cards(&state, first));
    session(&mut table, |session| {
        session.arrived.push_back(Move::from(discard))
    });
    table.step();
    assert!(layout(&mut table).is_none());
    assert!(!asked(&table));
    let waiting = table
        .texts()
        .into_iter()
        .find(|text| text.ends_with("must discard"));
    let waiting = waiting.expect("the prompt names who must discard");
    assert!(waiting.contains(player_label(&state, second)));
    assert!(!waiting.contains(player_label(&state, first)));
}
