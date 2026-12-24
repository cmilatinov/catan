//! The menu Escape opens, on the whole table.

use calyx_engine::runtime::HostCommand;
use calyx_engine::ui::UiPoint;
use egui::{Key, Vec2};

use super::game_menu::{LEAVE, QUIT, RESUME};
use super::online_flow_tests::{play_to_the_clients_roll, step_until};
use super::online_game::Stop;
use super::screens::{CLOSE_GAME, LEAVE_ONLINE};
use super::test_games::{after_setup, won_game};
use super::test_table::Table;
use crate::rules::{GameState, Phase};

/// A local game started from the setup.
fn local_game() -> Table {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.step_until_the_game();
    table
}

fn menu_shows(table: &Table) -> bool {
    table.centre_of(RESUME).is_some()
}

fn shows(table: &Table, text: &str) -> bool {
    table.texts().join(" ").contains(text)
}

fn put_on_the_table(table: &mut Table, state: GameState) {
    table.write(|board| board.session.as_mut().expect("a game").state = state);
    table.step();
}

fn stop(table: &Table) -> Option<Stop> {
    table.read(|board| board.online_note().map(|note| note.stop))
}

#[test]
fn escape_opens_the_menu_and_escape_or_resume_closes_it() {
    let mut table = local_game();
    assert!(!menu_shows(&table));
    table.press_key(Key::Escape);
    assert!(menu_shows(&table));
    assert!(shows(&table, "this game is lost"));
    table.press_key(Key::Escape);
    assert!(!menu_shows(&table));
    table.press_key(Key::Escape);
    table.click(RESUME);
    assert!(!menu_shows(&table));
    assert!(table.game().is_some());
}

#[test]
fn the_menu_is_centred_wherever_the_view_of_the_game_is() {
    let mut table = local_game();
    table.press_key(Key::Escape);
    let centre = table.centre_of(RESUME).expect("the menu is open");
    assert!((centre.x - 640.0).abs() < 1.0);
    let moved = table.centre_from(UiPoint::new(300.0, 100.0), RESUME);
    assert_eq!(moved, Some(centre + Vec2::new(300.0, 100.0)));
}

#[test]
fn leaving_a_local_game_leads_to_the_setup_and_a_new_game_without_the_menu() {
    let mut table = local_game();
    table.press_key(Key::Escape);
    assert!(table.click(LEAVE).is_empty());
    assert!(table.game().is_none());
    assert!(!menu_shows(&table));
    table.press_key(Key::Escape);
    table.click("setup-start");
    table.step_until_the_game();
    assert!(!menu_shows(&table));
}

#[test]
fn clicks_and_the_chats_keys_do_not_reach_the_game_under_the_menu() {
    let mut table = local_game();
    put_on_the_table(&mut table, after_setup(7));
    let roll = table.centre_of("catan-roll").expect("the roll button");
    let chat = table.centre_of("catan-chat").expect("the chat's field");
    table.press_key(Key::Escape);
    table.press_at(roll);
    table.press_at(chat);
    table.press_key(Key::T);
    assert!(menu_shows(&table));
    assert!(!table.chat_is_open());
    // Tab stays in the menu, whose first button is Resume.
    table.press_key(Key::Tab);
    table.press_key(Key::Enter);
    assert!(!menu_shows(&table));
    assert_eq!(table.game().expect("a game").phase(), Phase::Roll);
    let tumbling =
        |table: &Table| table.read(|board| board.session.as_ref().expect("a game").dice.tumbling());
    assert!(!tumbling(&table));
    table.press_at(roll);
    assert!(tumbling(&table));
}

#[test]
fn escape_in_the_chat_closes_the_chat_only() {
    let mut table = local_game();
    table.press_key(Key::T);
    assert!(table.chat_is_open());
    table.press_key(Key::Escape);
    assert!(!table.chat_is_open());
    assert!(!menu_shows(&table));
    table.press_key(Key::Escape);
    assert!(menu_shows(&table));
}

#[test]
fn a_game_won_under_the_menu_shows_the_win_screen_alone() {
    let mut table = local_game();
    table.press_key(Key::Escape);
    put_on_the_table(&mut table, won_game());
    assert!(!menu_shows(&table));
    table.press_key(Key::Escape);
    assert!(!menu_shows(&table));
    table.click(CLOSE_GAME);
    assert!(table.centre_of("setup-start").is_some());
}

#[test]
fn a_guest_leaves_to_the_main_menu_and_the_host_waits() {
    let mut tables = play_to_the_clients_roll();
    tables[1].press_key(Key::Escape);
    assert!(shows(&tables[1], "the others wait"));
    tables[1].click(LEAVE);
    assert!(tables[1].centre_of("menu-join-online").is_some());
    assert!(tables[1].game().is_none());
    step_until(&mut tables, |tables| stop(&tables[0]) == Some(Stop::Paused));
    // The menu also opens over the paused game.
    tables[0].press_key(Key::Escape);
    assert!(shows(&tables[0], "the game ends for everyone"));
    tables[0].click(LEAVE);
    assert!(tables[0].centre_of("menu-host-online").is_some());
}

#[test]
fn a_host_who_leaves_or_quits_ends_the_game_also_under_an_open_menu() {
    for (id, commands) in [(LEAVE, &[][..]), (QUIT, &[HostCommand::Quit])] {
        let mut tables = play_to_the_clients_roll();
        tables[0].press_key(Key::Escape);
        tables[1].press_key(Key::Escape);
        assert!(menu_shows(&tables[1]));
        assert_eq!(tables[0].click(id), commands);
        assert!(tables[0].network().host_addr().is_none());
        // The host's program is gone from here on.
        step_until(&mut tables[1..], |tables| {
            stop(&tables[0]) == Some(Stop::Over)
        });
        assert!(!menu_shows(&tables[1]));
        tables[1].click(LEAVE_ONLINE);
        assert!(tables[1].centre_of("menu-join-online").is_some());
    }
}

#[test]
fn an_online_game_goes_on_behind_the_menu() {
    let mut tables = play_to_the_clients_roll();
    tables[0].press_key(Key::Escape);
    tables[1].click("catan-roll");
    step_until(&mut tables, |tables| {
        let game = tables[0].game().expect("a game");
        game.active_player().index() == 1 && game.phase() != Phase::Roll
    });
    assert!(menu_shows(&tables[0]));
}
