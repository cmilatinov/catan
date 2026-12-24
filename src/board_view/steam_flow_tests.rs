//! Playing with Steam friends through the screens. The tests supply what Steam would say, and
//! the sessions run over localhost in place of Steam.

use std::net::UdpSocket;
use std::time::{Duration, Instant};

use calyx_engine::net::Network;
use calyx_engine::steam::{JoinRequest, LobbyId};
use calyx_engine::test_support::test_game_context;

use super::front::LobbyView;
use super::test_table::Table;
use crate::online_session::{OnlineSession, Opening};
use crate::rules::{MapChoice, PlayerColor, Seed};

/// How long a test waits for the tables to reach a state before it fails.
const PATIENCE: Duration = Duration::from_secs(20);
const STEAM_ENTRY: &str = "menu-steam-friends";
const INVITE: &str = "lobby-invite";
const NO_STEAM: &str = "Start Steam, then restart Catan";
/// What a table says when it tried to reach Steam, which no test has.
const TRIED: &str = "Could not play over Steam: Steam is unavailable.";
const LOBBY_UNREACHABLE: &str = "Could not join the lobby. It may be full, closed or out of reach.";

/// Whether `table` shows `text`, over as many lines as it takes.
fn shows(table: &Table, text: &str) -> bool {
    table.texts().join(" ").contains(text)
}

fn on_the_menu(table: &Table) -> bool {
    table.centre_of("menu-quit").is_some()
}

fn joining() -> Opening {
    Opening::JoinSteam {
        request: JoinRequest {
            lobby: LobbyId(7),
            friend_name: "Ann".to_owned(),
        },
    }
}

/// Opens the lobby of a player called Ann at `table`. Steam has yet to open it.
fn host(table: &mut Table) {
    let mut network = Network::default();
    network.host("127.0.0.1:0".parse().unwrap()).unwrap();
    let session = OnlineSession::steam_host("Ann".to_owned(), MapChoice::random(Seed(7)));
    table.play_over(session, Opening::HostSteam, network);
    table.step();
}

/// Has a friend called `name` join the lobby of `host` at `table`.
fn join(table: &mut Table, host: &Table, name: &str) {
    let mut network = Network::default();
    let address = host.network().host_addr().expect("the lobby is open");
    network.connect(address).unwrap();
    table.play_over(
        OnlineSession::steam_guest(name.to_owned()),
        joining(),
        network,
    );
    table.step();
}

fn lobby_names(table: &Table) -> Vec<String> {
    match table.read(|board| board.online.lobby()) {
        Some(LobbyView::Open { players, .. }) => players.into_iter().map(|p| p.name).collect(),
        _ => Vec::new(),
    }
}

/// Steps every table until `reached` holds.
fn step_until(tables: &mut [Table], reached: impl Fn(&[Table]) -> bool) {
    let start = Instant::now();
    while !reached(tables) {
        assert!(start.elapsed() < PATIENCE, "the tables never got there");
        tables.iter_mut().for_each(|table| {
            table.step();
        });
        std::thread::sleep(Duration::from_millis(1));
    }
}

/// A network that just lost its session before it had one, as when Steam's lobby fails.
fn lost_network() -> Network {
    let silent = UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut resources = test_game_context().resources;
    resources
        .network
        .connect(silent.local_addr().unwrap())
        .unwrap();
    resources.time.advance_by(60.0);
    resources.network.update(&mut resources.time);
    resources.network
}

#[test]
fn without_steam_the_entry_is_greyed_out_and_says_what_to_do() {
    let mut table = Table::new();
    assert!(shows(&table, "Play with Steam friends"));
    assert!(table.centre_of(STEAM_ENTRY).is_none());
    assert!(shows(&table, NO_STEAM));
    table.click("menu-host-online");
    assert!(table.centre_of("online-submit").is_some());
}

#[test]
fn with_steam_the_entry_opens_a_lobby_without_a_form() {
    let mut table = Table::new();
    table.start_steam("Ann");
    assert!(!shows(&table, NO_STEAM));
    table.click(STEAM_ENTRY);
    assert!(table.centre_of("online-name").is_none());
    assert!(on_the_menu(&table));
    assert!(shows(&table, TRIED));
    // The problem is gone once the player goes on.
    table.click("menu-local-game");
    table.click("setup-back");
    assert!(!shows(&table, TRIED));
}

#[test]
fn an_accepted_invite_joins_at_once_before_a_game() {
    for clicks in [&[][..], &["menu-local-game"], &["menu-join-online"]] {
        let mut table = Table::new();
        table.start_steam("Bob");
        for id in clicks {
            table.click(id);
        }
        assert!(!shows(&table, TRIED));
        table.accept_invite("Ann");
        assert!(shows(&table, TRIED), "after {clicks:?}");
        assert!(on_the_menu(&table));
    }
}

#[test]
fn an_accepted_invite_leaves_a_lobby_and_a_game_alone() {
    let mut table = Table::with_models();
    table.start_steam("Ann");
    host(&mut table);
    table.accept_invite("Cleo");
    assert_eq!(lobby_names(&table), ["Ann"]);
    assert!(table.network().host_addr().is_some());
    table.click("lobby-leave");
    assert!(on_the_menu(&table));
    assert!(!shows(&table, TRIED));

    table.click("menu-local-game");
    table.click("setup-start");
    table.accept_invite("Cleo");
    table.step_until_the_game();
    let game = table.game();
    table.accept_invite("Cleo");
    assert!(game.is_some());
    assert_eq!(table.game(), game);
}

#[test]
fn a_steam_lobby_invites_friends_in_place_of_an_address() {
    let mut table = Table::new();
    host(&mut table);
    assert!(shows(&table, "Invite friends"));
    assert!(!shows(&table, "Friends join at"));
    assert!(table.centre_of(INVITE).is_none(), "Steam has no lobby yet");
    table.write(|board| board.online.steam_lobby = Some(LobbyId(7)));
    table.step();
    table.click(INVITE);
    assert_eq!(lobby_names(&table), ["Ann"]);
}

#[test]
fn steam_friends_choose_colors_and_a_map_and_start() {
    let mut tables = [Table::with_models(), Table::with_models()];
    host(&mut tables[0]);
    let [first, second] = &mut tables;
    join(second, first, "Ann");
    assert!(shows(second, "Waiting for Ann to answer."));
    step_until(&mut tables, |tables| {
        tables
            .iter()
            .all(|table| lobby_names(table) == ["Ann", "Ann 2"])
    });
    assert!(shows(&tables[1], "Hosted by Ann"));
    assert!(!shows(&tables[1], "Invite friends"));
    tables[1].click("lobby-color-Purple");
    tables[0].click("map-new");
    tables[0].step();
    let map = tables[0].read(|board| board.online.lobby_map());
    step_until(&mut tables, |tables| {
        tables[1].read(|board| {
            let own = board.online.lobby().and_then(|lobby| match lobby {
                LobbyView::Open { own, .. } => Some(own.color),
                LobbyView::Joining { .. } => None,
            });
            own == Some(PlayerColor::Purple) && board.online.lobby_map() == map
        })
    });
    tables[0].click("lobby-start");
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| table.game().is_some())
    });
    let game = tables[0].game().unwrap();
    assert_eq!(tables[1].game().as_ref(), Some(&game));
    assert_eq!(game.players()[1].name, "Ann 2");
    assert_eq!(game.players()[1].color, PlayerColor::Purple);
}

#[test]
fn a_lobby_that_cannot_be_joined_is_told_on_the_menu() {
    let mut table = Table::new();
    table.start_steam("Bob");
    let session = OnlineSession::steam_guest("Bob".to_owned());
    table.play_over(session, joining(), lost_network());
    table.step();
    assert!(on_the_menu(&table));
    assert!(shows(&table, LOBBY_UNREACHABLE), "{:?}", table.texts());
    assert!(table.centre_of(STEAM_ENTRY).is_some());
}

#[test]
fn a_lobby_steam_could_not_open_is_told_on_the_menu() {
    let mut table = Table::new();
    table.start_steam("Ann");
    let session = OnlineSession::steam_host("Ann".to_owned(), MapChoice::random(Seed(7)));
    table.play_over(session, Opening::HostSteam, lost_network());
    table.step();
    assert!(on_the_menu(&table));
    assert!(shows(&table, "Steam could not open a lobby. Try again."));
}

#[test]
fn a_friend_the_host_refuses_reads_why_on_the_menu() {
    let mut tables: Vec<Table> = (0..5).map(|_| Table::new()).collect();
    host(&mut tables[0]);
    for guest in 1..5 {
        let (joined, rest) = tables.split_at_mut(guest);
        join(&mut rest[0], &joined[0], "Bob");
        step_until(&mut tables[..=guest], |tables| {
            lobby_names(&tables[guest]).len() == guest + 1 || on_the_menu(&tables[guest])
        });
    }
    assert!(shows(&tables[4], "The lobby is full: a game takes 4."));
    assert_eq!(lobby_names(&tables[0]).len(), 4);
}
