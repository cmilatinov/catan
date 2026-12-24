//! The menus used with a fake controller.

use std::net::UdpSocket;
use std::time::{Duration, Instant};

use calyx_engine::input::{GamepadButton, GamepadStickAxis};
use calyx_engine::runtime::HostCommand;
use calyx_engine::test_support::test_game_context;
use egui::Key;

use super::front::LobbyView;
use super::game_menu::{LEAVE, QUIT, RESUME};
use super::online_game::OnlineGame;
use super::screens::LEAVE_ONLINE;
use super::test_games::after_setup;
use super::test_table::Table;
use super::BoardController;
use crate::online_session::{Launch, OnlineSession, Opening};
use crate::rules::{MapStyle, PlayerColor};

const A: GamepadButton = GamepadButton::South;
const B: GamepadButton = GamepadButton::East;
const START: GamepadButton = GamepadButton::Start;
const UP: GamepadButton = GamepadButton::DPadUp;
const DOWN: GamepadButton = GamepadButton::DPadDown;
const LEFT: GamepadButton = GamepadButton::DPadLeft;
const RIGHT: GamepadButton = GamepadButton::DPadRight;

const PATIENCE: Duration = Duration::from_secs(20);

/// Presses `button` and checks what is selected then.
#[track_caller]
fn moves(table: &mut Table, button: GamepadButton, selected: &str) {
    table.press_button(button);
    assert_eq!(table.selected().as_deref(), Some(selected), "{button:?}");
}

/// Opens a lobby for a player called Ann on this machine.
fn host() -> Table {
    let mut table = Table::with_models();
    table.open_online(&Launch {
        opening: Opening::Host {
            address: "127.0.0.1:0".parse().unwrap(),
        },
        name: "Ann".to_owned(),
        start_at: None,
    });
    table.step();
    assert!(table.centre_of("lobby-leave").is_some());
    table
}

/// Joins the lobby at `host` as a player called `name`.
fn join(host: &Table, name: &str) -> Table {
    let address = host.network().host_addr().expect("the lobby is open");
    let mut table = Table::with_models();
    table.open_online(&Launch {
        opening: Opening::Join { address },
        name: name.to_owned(),
        start_at: None,
    });
    table
}

fn step_until(tables: &mut [Table], reached: impl Fn(&[Table]) -> bool) {
    let start = Instant::now();
    while !reached(tables) {
        assert!(start.elapsed() < PATIENCE, "the tables never got there");
        for table in tables.iter_mut() {
            table.step();
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// How many players the lobby at `table` shows, and the own color.
fn lobby(table: &Table) -> Option<(usize, PlayerColor)> {
    match table.read(|board| board.online.lobby()) {
        Some(LobbyView::Open { players, own, .. }) => Some((players.len(), own.color)),
        _ => None,
    }
}

/// The problem the online form shows.
fn problem(table: &Table) -> String {
    let problem = |board: &BoardController| board.front.online_problem().map(str::to_owned);
    table.read(problem).unwrap_or_default()
}

#[test]
fn the_main_menu_skips_a_disabled_entry_and_quits() {
    let mut table = Table::with_models();
    assert_eq!(table.selected(), None);
    moves(&mut table, DOWN, "menu-local-game");
    // Without Steam its entry cannot be used.
    moves(&mut table, DOWN, "menu-host-online");
    moves(&mut table, UP, "menu-local-game");
    moves(&mut table, UP, "menu-local-game");
    moves(&mut table, DOWN, "menu-host-online");
    moves(&mut table, DOWN, "menu-join-online");
    moves(&mut table, DOWN, "menu-quit");
    assert!(table.press_button(B).is_empty());
    assert!(table.centre_of("menu-quit").is_some());
    assert_eq!(table.press_button(A), [HostCommand::Quit]);
}

#[test]
fn the_first_press_only_shows_the_selection() {
    let mut table = Table::with_models();
    moves(&mut table, A, "menu-local-game");
    moves(&mut table, A, "setup-start");
}

#[test]
fn the_setup_is_used_and_left_with_the_controller() {
    let mut table = Table::with_models();
    table.press_button(DOWN);
    moves(&mut table, A, "setup-start");
    moves(&mut table, LEFT, "setup-back");
    moves(&mut table, UP, "map-random");
    table.press_button(A);
    let style = table.read(|board| board.map.expect("a map").style);
    assert_eq!(style, MapStyle::Random);
    // Past the name fields to the row above them.
    moves(&mut table, LEFT, "map-balanced");
    moves(&mut table, UP, "setup-name-2");
    moves(&mut table, UP, "setup-name-1");
    moves(&mut table, UP, "setup-name-0");
    moves(&mut table, UP, "setup-2-players");
    moves(&mut table, RIGHT, "setup-3-players");
    moves(&mut table, RIGHT, "setup-4-players");
    table.press_button(A);
    assert_eq!(table.names().len(), 4);
    moves(&mut table, B, "menu-local-game");
    assert!(table.centre_of("setup-start").is_none());
}

#[test]
fn a_started_game_takes_nothing_from_the_controller() {
    let mut table = Table::with_models();
    for _ in 0..3 {
        table.press_button(A);
    }
    table.step_until_the_game();
    let before = table.game();
    for button in [DOWN, A, B, RIGHT, A] {
        table.press_button(button);
        assert_eq!(table.selected(), None);
    }
    assert_eq!(table.game(), before);
    assert!(!table.chat_is_open());
}

#[test]
fn the_online_forms_are_used_and_left_with_the_controller() {
    let mut table = Table::with_models();
    for _ in 0..2 {
        table.press_button(DOWN);
    }
    moves(&mut table, A, "online-submit");
    table.press_button(A);
    assert_eq!(problem(&table), "Type your name first.");
    moves(&mut table, UP, "online-name");
    moves(&mut table, DOWN, "online-back");
    moves(&mut table, A, "menu-local-game");

    for _ in 0..2 {
        table.press_button(DOWN);
    }
    moves(&mut table, A, "online-submit");
    moves(&mut table, UP, "online-address");
    moves(&mut table, UP, "online-name");
    // The keyboard types in the field the controller selected.
    table.type_text("Ann");
    moves(&mut table, DOWN, "online-address");
    moves(&mut table, DOWN, "online-back");
    moves(&mut table, RIGHT, "online-submit");
    table.press_button(A);
    assert_eq!(problem(&table), "Type the address the host's lobby shows.");
    moves(&mut table, B, "menu-local-game");
}

#[test]
fn the_lobby_is_used_and_left_with_the_controller() {
    let mut table = host();
    moves(&mut table, DOWN, "lobby-color-Red");
    moves(&mut table, RIGHT, "lobby-color-Blue");
    table.press_button(A);
    assert_eq!(lobby(&table), Some((1, PlayerColor::Blue)));
    moves(&mut table, DOWN, "map-random");
    // One player cannot start, so the row below has only Leave.
    moves(&mut table, DOWN, "lobby-leave");
    moves(&mut table, RIGHT, "lobby-leave");
    moves(&mut table, B, "menu-local-game");
    assert_eq!(lobby(&table), None);
}

#[test]
fn a_selected_button_that_gets_disabled_passes_the_selection_on() {
    let host = host();
    let guest = join(&host, "Bob");
    let mut tables = [host, guest];
    step_until(&mut tables, |tables| {
        tables
            .iter()
            .all(|table| lobby(table).is_some_and(|(players, _)| players == 2))
    });
    let [host, guest] = &mut tables;
    for button in [DOWN, DOWN, DOWN, RIGHT] {
        host.press_button(button);
    }
    assert_eq!(host.selected().as_deref(), Some("lobby-start"));
    guest.press_button(B);
    assert_eq!(lobby(guest), None);
    step_until(&mut tables, |tables| {
        lobby(&tables[0]).is_some_and(|(players, _)| players == 1)
    });
    for _ in 0..3 {
        tables[0].step();
    }
    // Not to Leave beside it, which a player about to press Start would then press.
    assert_eq!(tables[0].selected().as_deref(), Some("lobby-color-Red"));
}

#[test]
fn the_end_of_an_online_game_is_closed_with_the_controller() {
    for button in [A, B] {
        let mut network = test_game_context().resources.network;
        let address = "127.0.0.1:1".parse().unwrap();
        let session = OnlineSession::join(&mut network, address, "Bob".to_owned()).unwrap();
        let mut table = Table::with_models();
        table.write(|board| {
            board.online = OnlineGame::over(session, Opening::Join { address });
            board.online.fail("The game is over.".to_owned());
        });
        table.step();
        moves(&mut table, DOWN, LEAVE_ONLINE);
        moves(&mut table, button, "menu-local-game");
    }
}

#[test]
fn a_held_direction_moves_on_by_itself() {
    let mut table = Table::with_models();
    table.press_button(DOWN);
    table.gamepad().set_stick(GamepadStickAxis::LeftY, -0.4);
    table.step();
    table.step();
    assert_eq!(table.selected().as_deref(), Some("menu-local-game"));
    table.gamepad().set_stick(GamepadStickAxis::LeftY, -1.0);
    table.step();
    table.step();
    assert_eq!(table.selected().as_deref(), Some("menu-host-online"));
    // A second is long enough for the two entries below.
    for _ in 0..60 {
        table.step();
    }
    assert_eq!(table.selected().as_deref(), Some("menu-quit"));
}

#[test]
fn the_player_changes_between_mouse_keyboard_and_controller() {
    let mut table = Table::with_models();
    table.press_button(DOWN);
    // The mouse opens the setup, which selects nothing for the mouse player.
    table.click("menu-local-game");
    assert!(table.centre_of("setup-start").is_some());
    assert_eq!(table.selected(), None);
    table.click("setup-4-players");
    assert_eq!(table.names().len(), 4);
    table.click("setup-2-players");
    // The controller goes on from the last click.
    moves(&mut table, RIGHT, "setup-2-players");
    moves(&mut table, RIGHT, "setup-3-players");
    // Tab goes on from the controller, and the controller from Tab.
    table.press_key(Key::Tab);
    assert_eq!(table.selected(), None);
    table.press_key(Key::Enter);
    assert_eq!(table.names().len(), 4);
    moves(&mut table, LEFT, "setup-4-players");
    table.press_key(Key::Enter);
    assert_eq!(table.selected().as_deref(), Some("setup-4-players"));
    table.click("setup-back");
    assert_eq!(table.selected(), None);
    assert!(table.centre_of("menu-quit").is_some());
}

#[test]
fn a_join_on_its_way_is_cancelled_with_the_controller() {
    let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut table = Table::with_models();
    table.open_online(&Launch {
        opening: Opening::Join {
            address: silent.local_addr().unwrap(),
        },
        name: "Bob".to_owned(),
        start_at: None,
    });
    table.step();
    moves(&mut table, DOWN, "lobby-leave");
    moves(&mut table, B, "menu-local-game");
}

/// A local game in which a player is about to roll.
fn local_game() -> Table {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.step_until_the_game();
    table.write(|board| board.session.as_mut().expect("a game").state = after_setup(7));
    table.step();
    table
}

fn game_menu_shows(table: &Table) -> bool {
    table.centre_of(RESUME).is_some()
}

/// Checks that the game menu is closed and that nothing has the HUD's focus: Enter would press a
/// focused button, and opens the chat without one.
#[track_caller]
fn back_in_the_game(table: &mut Table) {
    assert!(!game_menu_shows(table));
    assert_eq!(table.selected(), None);
    table.press_key(Key::Enter);
    assert!(table.chat_is_open());
    table.press_key(Key::Escape);
    assert!(!table.chat_is_open());
}

#[test]
fn start_opens_the_game_menu_and_start_b_or_resume_closes_it() {
    let mut table = local_game();
    let before = table.game();
    for close in [START, B, A] {
        moves(&mut table, START, RESUME);
        assert!(game_menu_shows(&table));
        table.press_button(close);
        back_in_the_game(&mut table);
    }
    moves(&mut table, START, RESUME);
    moves(&mut table, DOWN, LEAVE);
    table.press_button(START);
    back_in_the_game(&mut table);
    assert_eq!(table.game(), before);
}

#[test]
fn only_the_game_menus_buttons_are_selected() {
    let mut table = local_game();
    moves(&mut table, START, RESUME);
    for button in [UP, LEFT, RIGHT] {
        moves(&mut table, button, RESUME);
    }
    moves(&mut table, DOWN, LEAVE);
    moves(&mut table, DOWN, QUIT);
    for button in [DOWN, LEFT, RIGHT] {
        moves(&mut table, button, QUIT);
    }
    assert_eq!(table.press_button(A), [HostCommand::Quit]);
}

#[test]
fn a_game_is_left_with_the_controller() {
    let mut table = local_game();
    table.press_button(START);
    moves(&mut table, DOWN, LEAVE);
    moves(&mut table, A, "setup-start");
    assert_eq!(table.game(), None);
}

#[test]
fn start_does_nothing_outside_a_game() {
    let mut table = Table::with_models();
    for entry in ["menu-local-game", "menu-host-online", "menu-join-online"] {
        assert!(table.press_button(START).is_empty());
        assert_eq!(table.selected(), None);
        table.click(entry);
        assert!(table.press_button(START).is_empty());
        assert_eq!(table.selected(), None);
        assert!(!game_menu_shows(&table));
        assert!(table.centre_of("menu-quit").is_none());
        table.press_button(B);
        // The mouse takes over from the controller.
        table.press_at(egui::Pos2::new(1270.0, 710.0));
    }
    let mut table = host();
    table.press_button(START);
    assert_eq!(table.selected(), None);
    assert!(lobby(&table).is_some());
}

#[test]
fn the_game_menu_takes_the_mouse_the_keyboard_and_the_controller_in_turn() {
    let mut table = local_game();
    // Escape opens it with nothing selected, and the first press shows the selection.
    table.press_key(Key::Escape);
    assert_eq!(table.selected(), None);
    moves(&mut table, DOWN, RESUME);
    // The first Escape only leaves the selected button, as after Tab.
    table.press_key(Key::Escape);
    assert!(game_menu_shows(&table));
    assert_eq!(table.selected(), None);
    table.press_key(Key::Escape);
    back_in_the_game(&mut table);
    table.press_button(START);
    table.click(RESUME);
    back_in_the_game(&mut table);
}

#[test]
fn start_opens_the_game_menu_from_the_chat_and_keeps_the_message() {
    let mut table = local_game();
    table.press_key(Key::T);
    table.type_text("Any sheep?");
    moves(&mut table, START, RESUME);
    assert!(!table.chat_is_open());
    table.press_button(B);
    assert!(!table.chat_is_open());
    let draft = |board: &BoardController| {
        let session = board.session.as_ref().expect("a game");
        session.chat.draft().to_owned()
    };
    assert_eq!(table.read(draft), "Any sheep?");
}
