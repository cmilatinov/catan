//! The front screens driven by clicks and typed text.

use std::time::Duration;

use calyx_engine::runtime::HostCommand;
use calyx_engine::test_support::test_game_context;

use super::online_game::OnlineGame;
use super::screens::{CLOSE_GAME, LEAVE_ONLINE};
use super::test_games::won_game;
use super::test_table::Table;
use crate::online_session::{Ending, OnlineSession, Opening};
use crate::rules::{Action, Board, MapChoice, MapStyle, Phase, PlayerId, Seed, SetupStep};

#[test]
fn names_typed_in_the_setup_reach_the_players() {
    let mut table = Table::new();
    table.click("menu-local-game");
    table.click("setup-name-0");
    table.type_text("Alice");
    table.click("setup-name-1");
    table.type_text("Bob the unreasonably long, whose name ends after fifty characters");
    table.click("setup-4-players");
    assert_eq!(
        table.names(),
        [
            "Alice",
            "Bob the unreasonably long, whose name ends after f",
            "Player 3",
            "Player 4"
        ]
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

/// A client's session whose host quit after the client joined its lobby, and its opening.
fn left_by_its_host() -> (OnlineSession, Opening) {
    let (mut hosting, mut joined) = (test_game_context(), test_game_context());
    let address = "127.0.0.1:0".parse().unwrap();
    let network = &mut hosting.resources.network;
    let map = MapChoice::random(Seed(7));
    let mut host = OnlineSession::host(network, address, "Ann".to_owned(), map).unwrap();
    let address = network.host_addr().unwrap();
    let network = &mut joined.resources.network;
    let mut client = OnlineSession::join(network, address, "Bob".to_owned()).unwrap();
    let frame = Duration::from_millis(1);
    while client.lobby().is_none() {
        assert_eq!(client.ending(), None);
        hosting.update();
        host.update(&mut hosting.resources.network, frame);
        joined.update();
        client.update(&mut joined.resources.network, frame);
        std::thread::sleep(frame);
    }
    host.leave(&mut hosting.resources.network);
    while client.ending().is_none() {
        joined.update();
        client.update(&mut joined.resources.network, frame);
        std::thread::sleep(frame);
    }
    (client, Opening::Join { address })
}

#[test]
fn a_client_whose_host_left_reads_it_and_returns_to_the_menu() {
    let (session, opening) = left_by_its_host();
    assert_eq!(session.ending(), Some(Ending::HostLeft));
    let mut table = Table::new();
    table.click("menu-local-game");
    table.write(|board| board.online = OnlineGame::over(session, opening));
    table.step();
    assert!(table.centre_of("menu-local-game").is_none());
    table.click(LEAVE_ONLINE);
    assert!(table.centre_of("menu-local-game").is_some());
}

#[test]
fn the_camera_drifts_behind_the_menu() {
    assert!(Table::new().camera_drifts());
}

#[test]
fn a_won_local_game_leads_to_a_new_game() {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.step_until_the_game();
    table.write(|board| board.session.as_mut().expect("a game").state = won_game());
    table.step();
    assert!(table.texts().contains(&"New game".to_owned()));
    table.click(CLOSE_GAME);
    assert!(table.centre_of("setup-start").is_some());
}

#[test]
fn a_local_game_starts_with_the_players_of_the_setup() {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-name-0");
    table.type_text("Alice");
    table.click("setup-start");
    assert!(table.centre_of("setup-start").is_none());
    assert!(table.centre_of("menu-quit").is_none());
    table.step_until_the_game();
    let game = table.game().expect("the game started");
    let names: Vec<&str> = game.players().iter().map(|p| p.name.as_str()).collect();
    assert_eq!(names, ["Alice", "Player 2", "Player 3"]);
    assert_eq!(game.phase(), Phase::SetupForward(SetupStep::Settlement));
    table.step();
    assert!(!table.camera_drifts());
}

#[test]
fn a_move_that_arrives_while_the_board_loads_is_played_on_it() {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    table.click("setup-start");
    table.write(|board| {
        let upcoming = board.upcoming.as_mut().expect("the board still loads");
        let player = upcoming.state.active_player();
        let corner = upcoming.state.legal_corners()[0];
        let action = Action::place_settlement(player, corner);
        upcoming.arrived.push_back(action.into());
    });
    table.step_until_the_game();
    table.step();
    let game = table.game().unwrap();
    assert_eq!(game.victory_points(PlayerId(0)), 1);
}

/// The map of the board on the table behind the menu.
fn map_on_the_table(table: &Table) -> MapChoice {
    table.read(|board| board.backdrop.as_ref().expect("a board on the table").map)
}

#[test]
fn a_local_game_starts_on_the_map_the_setup_shows() {
    let mut table = Table::with_models();
    table.click("menu-local-game");
    let first = map_on_the_table(&table);
    assert_eq!(first.style, MapStyle::Balanced);
    table.click("map-new");
    table.step();
    let second = map_on_the_table(&table);
    assert_ne!(first.seed, second.seed);
    table.click("map-random");
    table.step();
    let shown = map_on_the_table(&table);
    assert_eq!(shown, MapChoice::random(second.seed));
    table.click("setup-start");
    table.step_until_the_game();
    let game = table.game().expect("the game started");
    assert_eq!(game.board(), &Board::from_choice(shown));
}
