//! The front screens driven by clicks and typed text.

use calyx_engine::runtime::HostCommand;

use super::test_table::Table;
use crate::rules::{Phase, SetupStep};

#[test]
fn names_typed_in_the_setup_reach_the_players() {
    let mut table = Table::new();
    table.click("menu-local-game");
    table.click("setup-name-0");
    table.type_text("Alice");
    table.click("setup-name-1");
    table.type_text("Bob the unreasonably long");
    table.click("setup-4-players");
    assert_eq!(
        table.names(),
        ["Alice", "Bob the unre", "Player 3", "Player 4"]
    );
}

#[test]
fn back_returns_to_the_menu_and_quit_closes_the_player() {
    let mut table = Table::new();
    assert!(table.click("menu-local-game").is_empty());
    assert!(table.centre_of("menu-quit").is_none());
    assert!(table.click("setup-back").is_empty());
    assert_eq!(table.click("menu-quit"), [HostCommand::Quit]);
}

#[test]
fn the_camera_drifts_behind_the_menu() {
    assert!(Table::new().camera_drifts());
}

#[test]
fn a_local_game_starts_with_the_players_of_the_setup() {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-name-0");
    table.type_text("Alice");
    table.click("setup-start");
    let game = table.game().expect("the game started");
    let names: Vec<&str> = game.players().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Alice", "Player 2", "Player 3"]);
    assert_eq!(game.phase(), Phase::SetupForward(SetupStep::Settlement));
    table.step();
    assert!(!table.camera_drifts());
}
