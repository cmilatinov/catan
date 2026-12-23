//! The chat and the forms used with the keyboard, on the whole table.

use egui::{Key, Pos2};

use super::chat::CHAT_INPUT;
use super::test_table::Table;

/// A local game that Ann and two others just started from the setup, by keyboard alone once a
/// name has the caret.
fn local_game() -> Table {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-name-0");
    table.type_text("Ann");
    table.press_key(Key::Enter);
    table.step_until_the_game();
    table
}

#[test]
fn a_player_opens_the_chat_says_something_and_closes_it_with_the_keyboard() {
    let mut table = local_game();
    for key in [Key::Enter, Key::T] {
        assert!(!table.chat_is_open());
        table.press_key(key);
        assert!(table.chat_is_open(), "{key:?} opens the chat");
        table.type_text("got wheat?");
        table.press_key(Key::Enter);
        assert!(!table.chat_is_open());
        let last = table.chat().pop();
        assert_eq!(last.as_deref(), Some("Ann: got wheat?"));
    }
    let said = table.chat().len();
    table.click(CHAT_INPUT);
    assert!(table.chat_is_open());
    table.press_key(Key::Escape);
    assert!(!table.chat_is_open());
    assert_eq!(table.chat().len(), said);
}

#[test]
fn the_wheel_scrolls_the_open_chat_and_zooms_everywhere_else() {
    let mut table = local_game();
    for number in 0..40 {
        table.press_key(Key::T);
        table.type_text(&format!("line {number}"));
        table.press_key(Key::Enter);
    }
    let shows = |table: &Table, line: &str| table.texts().iter().any(|text| text == line);
    table.press_key(Key::T);
    assert!(shows(&table, ": line 39"));
    let field = table.centre_of(CHAT_INPUT).expect("the chat's field");
    let over_chat = Pos2::new(field.x, field.y - 40.0);
    let far = table.camera_distance();
    table.scroll_at(over_chat, 200.0);
    assert_eq!(table.camera_distance(), far);
    assert!(!shows(&table, ": line 39"));
    table.scroll_at(Pos2::new(640.0, 300.0), 200.0);
    assert!(table.camera_distance() < far);
}

#[test]
fn tab_moves_through_a_form_and_enter_submits_it() {
    let mut table = Table::new();
    table.click("menu-join-online");
    table.click("online-name");
    table.type_text("Bob");
    table.press_key(Key::Tab);
    table.type_text("nowhere");
    table.press_key(Key::Enter);
    let problem = table.read(|board| board.front.online_problem().map(str::to_owned));
    let problem = problem.expect("the address is none");
    assert!(problem.starts_with("That is not an address"), "{problem}");
}
