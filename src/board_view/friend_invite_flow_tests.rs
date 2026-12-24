//! Join requests from Steam during a lobby or a game, and players who drop out of a Steam game
//! and come back. The tests supply the requests, and the sessions run over localhost.

use calyx_engine::input::GamepadButton;
use calyx_engine::net::Network;
use calyx_engine::steam::LobbyId;
use egui::Key;

use super::friend_invite::{JOIN, STAY};
use super::game_menu::RESUME;
use super::online_game::Stop;
use super::screens::{CLOSE_GAME, LEAVE_ONLINE};
use super::steam_flow_tests::{
    host, join, joining, lobby_names, lost_network, on_the_menu, shows, step_until, LOBBY, TRIED,
};
use super::test_games::{after_setup, won_game};
use super::test_table::Table;
use crate::online_session::{OnlineSession, Opening};
use crate::rules::{GameState, MapChoice, PlayerId, Seed};

/// The lobby of another friend, called Cleo.
const CLEOS_LOBBY: LobbyId = LobbyId(8);

fn asks(table: &Table) -> bool {
    table.centre_of(STAY).is_some()
}

fn local_game() -> Table {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.step_until_the_game();
    table
}

fn put_on_the_table(table: &mut Table, state: GameState) {
    table.write(|board| board.session.as_mut().expect("a game").state = state);
    table.step();
}

fn stop(table: &Table) -> Option<Stop> {
    table.read(|board| board.online_note().map(|note| note.stop))
}

/// Starts the game of the lobby at the first table once both players are in it.
fn start(tables: &mut [Table; 2]) {
    step_until(tables, |tables| {
        tables.iter().all(|table| lobby_names(table).len() == 2)
    });
    tables[0].click("lobby-start");
    step_until(tables, |tables| {
        tables.iter().all(|table| table.game().is_some())
    });
}

/// Ann's game with her Steam friend Bob.
fn steam_game() -> [Table; 2] {
    let mut tables = [Table::with_models(), Table::with_models()];
    host(&mut tables[0]);
    let [ann, bob] = &mut tables;
    join(bob, ann, "Bob");
    start(&mut tables);
    tables
}

/// Has Bob at `table` join Ann's lobby at `host`, which knows him by his name: a socket has a new
/// account on each connection. The tests in `online/tests/accounts.rs` find seats by account.
fn join_by_name(table: &mut Table, host: &Table) {
    let mut network = Network::default();
    let address = host.network().host_addr().expect("the lobby is open");
    let session = OnlineSession::join(&mut network, address, "Bob".to_owned()).unwrap();
    table.play_over(session, joining(), network);
    table.step();
}

#[test]
fn an_invite_in_a_lobby_asks_and_staying_changes_nothing() {
    let mut table = Table::with_models();
    host(&mut table);
    table.accept_invite("Cleo", CLEOS_LOBBY);
    assert!(shows(&table, "Leave this game and join Cleo?"));
    assert!(shows(&table, "the lobby closes for everyone"));
    table.click(STAY);
    assert!(!asks(&table));
    table.accept_invite("Cleo", CLEOS_LOBBY);
    table.press_key(Key::Escape);
    assert!(!asks(&table));
    assert_eq!(lobby_names(&table), ["Ann"]);
    assert!(table.network().host_addr().is_some());

    table.accept_invite("Cleo", CLEOS_LOBBY);
    table.click(JOIN);
    assert!(table.network().host_addr().is_none());
    assert!(on_the_menu(&table));
    assert!(shows(&table, TRIED));
}

#[test]
fn an_invite_in_a_local_game_asks_and_staying_changes_nothing() {
    let mut table = local_game();
    let game = table.game();
    table.press_key(Key::T);
    table.accept_invite("Cleo", CLEOS_LOBBY);
    table.step();
    assert!(shows(&table, "Leave this game and join Cleo?"));
    assert!(shows(&table, "If you leave, this game is lost."));
    assert!(!table.chat_is_open());
    table.press_key(Key::T);
    assert!(!table.chat_is_open());
    // Escape answers the question and does not open the menu.
    table.press_key(Key::Escape);
    assert!(!asks(&table));
    assert!(table.centre_of(RESUME).is_none());
    assert_eq!(table.game(), game);

    table.accept_invite("Cleo", CLEOS_LOBBY);
    table.click(JOIN);
    assert!(table.game().is_none());
    assert!(on_the_menu(&table));
    assert!(shows(&table, TRIED));
}

#[test]
fn the_controller_answers_the_question_over_the_game_menu() {
    let mut table = local_game();
    for stay in [GamepadButton::East, GamepadButton::Start] {
        table.press_button(GamepadButton::Start);
        assert_eq!(table.selected().as_deref(), Some(RESUME));
        table.accept_invite("Cleo", CLEOS_LOBBY);
        table.step();
        assert_eq!(table.selected().as_deref(), Some(STAY));
        table.press_button(stay);
        assert!(!asks(&table));
        // The menu is still there, and is the next to close.
        assert_eq!(table.selected().as_deref(), Some(RESUME));
        table.press_button(GamepadButton::East);
        assert!(table.centre_of(RESUME).is_none());
    }
    assert!(table.game().is_some());
    table.accept_invite("Cleo", CLEOS_LOBBY);
    // The first press only shows the selection, on the answer that loses nothing.
    table.press_button(GamepadButton::South);
    assert_eq!(table.selected().as_deref(), Some(STAY));
    table.press_button(GamepadButton::DPadRight);
    assert_eq!(table.selected().as_deref(), Some(JOIN));
    table.press_button(GamepadButton::South);
    assert!(shows(&table, TRIED));
}

#[test]
fn a_game_starts_behind_the_question() {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    assert!(table.game().is_none());
    table.accept_invite("Cleo", CLEOS_LOBBY);
    assert!(shows(&table, "this game is lost"));
    table.step_until_the_game();
    assert!(asks(&table));
    table.click(STAY);
    assert!(table.game().is_some());
}

#[test]
fn an_invite_in_the_frame_the_host_starts_the_match_asks() {
    let mut tables = [Table::with_models(), Table::with_models()];
    host(&mut tables[0]);
    let [ann, bob] = &mut tables;
    join(bob, ann, "Bob");
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| lobby_names(table).len() == 2)
    });
    let ann = &mut tables[0];
    // The invite comes before the next frame, which puts the game on its way.
    ann.write(|board| board.online.start());
    ann.accept_invite("Cleo", CLEOS_LOBBY);
    assert!(shows(ann, "If you leave, the game ends for everyone."));
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| table.game().is_some())
    });
    assert!(asks(&tables[0]));
}

#[test]
fn an_open_question_says_what_leaving_costs_in_the_frame_of_the_start() {
    let mut tables = [Table::with_models(), Table::with_models()];
    host(&mut tables[0]);
    let [ann, bob] = &mut tables;
    join(bob, ann, "Bob");
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| lobby_names(table).len() == 2)
    });
    let ann = &mut tables[0];
    ann.accept_invite("Cleo", CLEOS_LOBBY);
    ann.write(|board| board.online.start());
    assert!(shows(ann, "If you leave, the game ends for everyone."));
}

#[test]
fn a_game_that_ends_behind_the_question_leaves_it_open() {
    let mut table = local_game();
    table.accept_invite("Cleo", CLEOS_LOBBY);
    put_on_the_table(&mut table, won_game());
    assert!(shows(&table, "There is nothing left to leave here."));
    table.click(STAY);
    assert!(table.centre_of(CLOSE_GAME).is_some());
    // From the win screen there is nothing to lose.
    table.accept_invite("Cleo", CLEOS_LOBBY);
    assert!(!asks(&table));
    assert!(table.game().is_none());
    assert!(shows(&table, TRIED));
}

#[test]
fn the_newest_request_counts() {
    let mut table = Table::new();
    host(&mut table);
    table.write(|board| board.online.steam_lobby = Some(LOBBY));
    table.accept_invite("Dana", LobbyId(9));
    table.accept_invite("Cleo", CLEOS_LOBBY);
    assert!(shows(&table, "join Cleo?"));
    // This is the lobby the player is in, so they stay.
    table.accept_invite("Bob", LOBBY);
    assert!(!asks(&table));
    assert_eq!(lobby_names(&table), ["Ann"]);
}

#[test]
fn a_request_replaces_a_join_that_waits_unless_it_is_the_same() {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut table = Table::new();
    let mut network = Network::default();
    network.connect(silent.local_addr().unwrap()).unwrap();
    let session = OnlineSession::steam_guest("Bob".to_owned());
    table.play_over(session, joining(), network);
    table.step();
    table.accept_invite("Ann", LOBBY);
    assert!(shows(&table, "Waiting for Ann to answer."));
    table.accept_invite("Cleo", CLEOS_LOBBY);
    assert!(!asks(&table));
    assert!(shows(&table, TRIED));
}

#[test]
fn an_online_game_goes_on_behind_the_question() {
    let mut tables = steam_game();
    let game = after_setup(7);
    for table in &mut tables {
        put_on_the_table(table, game.clone());
    }
    let [ann, bob] = &mut tables;
    ann.accept_invite("Cleo", CLEOS_LOBBY);
    assert!(shows(ann, "the game ends for everyone"));
    bob.accept_invite("Cleo", CLEOS_LOBBY);
    assert!(shows(bob, "the others wait until you join again"));
    bob.click(STAY);
    bob.press_key(Key::T);
    bob.type_text("hurry up");
    bob.press_key(Key::Enter);
    step_until(&mut tables, |tables| {
        let mut lines = tables[0].chat().into_iter();
        lines.any(|line| line.ends_with(": hurry up"))
    });
    assert!(asks(&tables[0]));
    // Bob leaves, and Ann reads it behind her question.
    tables[1].accept_invite("Cleo", CLEOS_LOBBY);
    tables[1].click(JOIN);
    assert!(shows(&tables[1], TRIED));
    step_until(&mut tables, |tables| stop(&tables[0]) == Some(Stop::Paused));
    assert!(asks(&tables[0]));
}

#[test]
fn a_dropped_guest_rejoins_through_steam_and_the_game_resumes() {
    let mut tables = [Table::with_models(), Table::with_models()];
    let mut network = Network::default();
    let address = "127.0.0.1:0".parse().unwrap();
    let map = MapChoice::random(Seed(7));
    let session = OnlineSession::host(&mut network, address, "Ann".to_owned(), map).unwrap();
    tables[0].play_over(session, Opening::HostSteam, network);
    tables[0].step();
    let [ann, bob] = &mut tables;
    join_by_name(bob, ann);
    start(&mut tables);

    // Bob's connection is lost.
    let network = lost_network();
    tables[1].replace_network(network);
    step_until(&mut tables, |tables| {
        stop(&tables[0]) == Some(Stop::Paused) && stop(&tables[1]) == Some(Stop::Over)
    });
    assert!(shows(&tables[0], "Bob, who can rejoin through Steam"));
    assert!(shows(&tables[1], "Online game over"));

    // Join Game on Ann, whose lobby is the one Bob dropped from, asks nothing.
    let [ann, bob] = &mut tables;
    bob.accept_invite("Ann", LOBBY);
    assert!(!asks(bob));
    assert!(shows(bob, TRIED));
    join_by_name(bob, ann);
    step_until(&mut tables, |tables| {
        tables[1].game().is_some() && tables.iter().all(|table| stop(table).is_none())
    });
    let seat = |table: &Table| table.read(|board| board.session.as_ref().unwrap().seat.owner());
    assert_eq!(seat(&tables[1]), Some(PlayerId(1)));
    assert_eq!(tables[0].game(), tables[1].game());

    // The game takes actions again.
    let before = tables[0].game().unwrap();
    assert!(before.phase().setup_step().is_some());
    let corner = before.legal_corners()[0];
    let action = crate::rules::Action::place_settlement(before.active_player(), corner);
    tables[0].write(|board| {
        let session = board.session.as_mut().unwrap();
        session.requests.push(action.into());
    });
    step_until(&mut tables, |tables| {
        tables
            .iter()
            .all(|table| table.game().is_some_and(|game| game != before))
    });
}

#[test]
fn a_friend_without_a_seat_reads_that_the_game_started_and_leaves() {
    let [ann, mut bob] = steam_game();
    bob.replace_network(Network::default());
    let mut tables = [ann, Table::new()];
    step_until(&mut tables, |tables| stop(&tables[0]) == Some(Stop::Paused));
    // Not even the name on the dropped seat gets another account in.
    let [ann, cleo] = &mut tables;
    join(cleo, ann, "Bob");
    step_until(&mut tables, |tables| on_the_menu(&tables[1]));
    assert!(shows(&tables[1], "The game has already started."));
    // The guest's network is a new one, which leaves the Steam lobby, and the host is alone.
    assert_eq!(tables[1].network().local_id(), None);
    step_until(&mut tables, |tables| tables[0].network().peers().is_empty());
    assert!(shows(&tables[0], "Bob, who can rejoin through Steam"));
}

#[test]
fn a_host_who_leaves_a_steam_lobby_or_game_ends_it_for_the_guest() {
    let mut lobby = [Table::new(), Table::new()];
    host(&mut lobby[0]);
    let [ann, bob] = &mut lobby;
    join(bob, ann, "Bob");
    step_until(&mut lobby, |tables| {
        tables.iter().all(|table| lobby_names(table).len() == 2)
    });
    for [mut ann, bob] in [lobby, steam_game()] {
        // The way to Cleo's lobby is one way to leave.
        ann.accept_invite("Cleo", CLEOS_LOBBY);
        ann.click(JOIN);
        let mut guests = [bob];
        step_until(&mut guests, |tables| stop(&tables[0]) == Some(Stop::Over));
        let [bob] = &mut guests;
        assert!(shows(bob, "The host left or the connection was lost."));
        // The engine leaves the Steam lobby with the connection.
        assert!(!bob.network().is_connected());
        bob.click(LEAVE_ONLINE);
        assert!(on_the_menu(bob));
        assert_eq!(bob.network().local_id(), None);
    }
}
