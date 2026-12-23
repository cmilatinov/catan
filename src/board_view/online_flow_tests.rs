//! Online games opened, joined and started through the screens, over localhost.

use std::net::{SocketAddr, UdpSocket};
use std::time::{Duration, Instant};

use super::front::LobbyView;
use super::moves::Move;
use super::screens::CLOSE_GAME;
use super::test_games::won_game;
use super::test_table::Table;
use super::BoardController;
use crate::dice::DiceRecording;
use crate::online::Recording;
use crate::online_session::{Launch, Opening};
use crate::rules::game::DEVELOPMENT_COST;
use crate::rules::{
    Action, Board, DevelopmentCard, Dice, GameState, Phase, PlayerColor, PlayerId, Resource,
    ResourceCounts, HIGHEST_FACE, LOWEST_FACE,
};

/// How long a test waits for the tables to reach a state before it fails.
const PATIENCE: Duration = Duration::from_secs(20);

fn localhost() -> SocketAddr {
    "127.0.0.1:0".parse().unwrap()
}

/// Opens `table`'s lobby by clicks, on any free port of this machine.
fn host(table: &mut Table) -> SocketAddr {
    let launch = Launch {
        opening: Opening::Host {
            address: localhost(),
        },
        name: String::new(),
        start_at: None,
    };
    table.write(|board| board.front.opening_online(&launch));
    table.click("menu-host-online");
    table.click("online-name");
    table.type_text("Ann");
    table.click("online-submit");
    table.network().host_addr().expect("the lobby is open")
}

fn join(table: &mut Table, name: &str, address: &str) {
    table.click("menu-join-online");
    table.click("online-name");
    table.type_text(name);
    table.click("online-address");
    table.type_text(address);
    table.click("online-submit");
}

fn lobby(table: &Table) -> Option<LobbyView> {
    table.read(|board| board.online.lobby())
}

/// The names in the lobby `table` shows.
fn lobby_names(table: &Table) -> Vec<String> {
    match lobby(table) {
        Some(LobbyView::Open { players, .. }) => players.into_iter().map(|p| p.name).collect(),
        _ => Vec::new(),
    }
}

fn own_color(table: &Table) -> Option<PlayerColor> {
    match lobby(table) {
        Some(LobbyView::Open { own, .. }) => Some(own.color),
        _ => None,
    }
}

/// Steps every table until `reached` holds.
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

/// The problem the online form shows.
fn problem(table: &Table) -> Option<String> {
    table.read(|board| board.front.online_problem().map(str::to_owned))
}

#[test]
fn three_players_meet_in_a_lobby_and_the_host_starts_the_game() {
    let mut tables = [
        Table::with_models(),
        Table::with_models(),
        Table::with_models(),
    ];
    let address = host(&mut tables[0]).to_string();
    assert!(tables[0].centre_of("lobby-leave").is_some());
    join(&mut tables[1], "Bob", &address);
    step_until(&mut tables, |tables| lobby_names(&tables[1]).len() == 2);
    join(&mut tables[2], "Cleo", &address);
    step_until(&mut tables, |tables| {
        tables
            .iter()
            .all(|table| lobby_names(table) == ["Ann", "Bob", "Cleo"])
    });
    assert!(tables[1].centre_of("lobby-start").is_none());

    tables[1].click("lobby-color-Purple");
    step_until(&mut tables, |tables| {
        own_color(&tables[1]) == Some(PlayerColor::Purple)
    });
    tables[0].click("lobby-start");
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| table.game().is_some())
    });
    let games: Vec<_> = tables.iter().filter_map(Table::game).collect();
    assert!(games.iter().all(|game| *game == games[0]));
    assert_eq!(games[0].players()[1].name, "Bob");
    assert_eq!(games[0].players()[1].color, PlayerColor::Purple);
}

#[test]
fn two_players_start_a_game_from_the_lobby() {
    let mut tables = [Table::with_models(), Table::with_models()];
    let address = host(&mut tables[0]).to_string();
    join(&mut tables[1], "Bob", &address);
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| lobby_names(table).len() == 2)
    });
    tables[0].click("lobby-start");
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| table.game().is_some())
    });
    let game = tables[1].game().expect("checked above");
    assert_eq!(game.players().len(), 2);
}

/// Starts a game between two machines and plays it to the second machine's first roll.
fn play_to_the_clients_roll() -> [Table; 2] {
    let mut tables = [Table::with_models(), Table::with_models()];
    let address = host(&mut tables[0]).to_string();
    join(&mut tables[1], "Bob", &address);
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| lobby_names(table).len() == 2)
    });
    tables[0].click("lobby-start");
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| table.game().is_some())
    });
    let start = Instant::now();
    loop {
        assert!(start.elapsed() < PATIENCE, "the client never got to roll");
        let game = game(&tables[0]);
        if game.active_player().index() == 1 && game.phase() == Phase::Roll {
            return tables;
        }
        ask(
            &mut tables[game.active_player().index()],
            next_action(&game),
        );
        step_until(&mut tables, |tables| {
            tables.iter().all(|table| self::game(table) != game)
        });
    }
}

fn game(table: &Table) -> GameState {
    table.game().expect("a game is on the table")
}

/// The first legal placement of the setup, or a roll that is no 7 and the end of the turn.
fn next_action(game: &GameState) -> Action {
    let player = game.active_player();
    match (game.phase().setup_step(), game.legal_corners().first()) {
        (Some(_), Some(&corner)) => Action::place_settlement(player, corner),
        (Some(_), None) => Action::place_road(player, game.legal_edges()[0]),
        (None, _) if game.phase() == Phase::Roll => Action::roll(
            player,
            Dice {
                first: 1,
                second: 2,
            },
        ),
        (None, _) => Action::end_turn(player),
    }
}

/// Has the player at `table` ask the host for `action`.
fn ask(table: &mut Table, action: Action) {
    table.write(|board| {
        let session = board.session.as_mut().unwrap();
        session.requests.push(action.into());
    });
}

fn tumbling(table: &Table) -> bool {
    table.read(|board| board.session.as_ref().unwrap().dice.tumbling())
}

fn waits_for_its_throw(table: &Table) -> bool {
    table.read(|board| board.session.as_ref().unwrap().throwing())
}

#[test]
fn a_client_sees_its_own_throw_before_the_host_answers() {
    let mut tables = play_to_the_clients_roll();
    let before = game(&tables[1]);
    tables[1].click("catan-roll");
    assert!(tumbling(&tables[1]), "the dice wait for the host");
    // The host stands still until the dice rest: the roll must wait for its answer.
    while tumbling(&tables[1]) {
        tables[1].step();
    }
    assert_eq!(game(&tables[1]), before);
    assert!(waits_for_its_throw(&tables[1]));
    step_until(&mut tables, |tables| {
        let again = tumbling(&tables[1]);
        assert!(!again, "the client plays its throw twice");
        game(&tables[1]).last_roll() != before.last_roll()
    });
    step_until(&mut tables, |tables| game(&tables[0]) == game(&tables[1]));
    assert!(!waits_for_its_throw(&tables[1]));
}

/// The roll without a 7 that pays the active player the most cards.
fn best_roll(game: &GameState) -> Action {
    let player = game.active_player();
    let faces = LOWEST_FACE..=HIGHEST_FACE;
    let rolls = faces
        .clone()
        .flat_map(|first| faces.clone().map(move |second| Dice { first, second }));
    let paid = |action: &Action| {
        let mut after = game.clone();
        after.apply(action).expect("a legal roll");
        after.player(player).hand.total()
    };
    rolls
        .filter(|dice| dice.total() != 7)
        .map(|dice| Action::roll(player, dice))
        .max_by_key(paid)
        .expect("a roll that is no 7")
}

/// A play of a development card the active player holds, if they may play one now.
fn card_play(game: &GameState) -> Option<Action> {
    let player = game.active_player();
    let card = *game.playable_development_cards().first()?;
    match card {
        DevelopmentCard::Knight(knight) => Some(Action::play_knight(player, knight)),
        DevelopmentCard::RoadBuilding => Some(Action::play_road_building(player)),
        DevelopmentCard::YearOfPlenty => {
            let resource = Resource::ALL
                .into_iter()
                .find(|&resource| game.bank().get(resource) >= 2)?;
            let mut cards = ResourceCounts::default();
            cards.add(resource, 2);
            Some(Action::play_year_of_plenty(player, cards))
        }
        DevelopmentCard::Monopoly => Some(Action::play_monopoly(player, Resource::Wood)),
        DevelopmentCard::VictoryPoint => None,
    }
}

/// What brings the active player closer to a development card after their roll: buying one,
/// trading for what it takes, or the end of the turn.
fn toward_a_card(game: &GameState) -> Action {
    let player = game.active_player();
    let buy = Action::buy_development_card(player);
    if game.check(&buy).is_ok() {
        return buy;
    }
    let hand = game.player(player).hand;
    let ratios = game.trade_ratios(player);
    let missing = |&resource: &Resource| hand.get(resource) < DEVELOPMENT_COST.get(resource);
    let wanted = Resource::ALL.into_iter().filter(missing);
    let trades = wanted.flat_map(|want| {
        let gives = Resource::ALL.into_iter();
        gives.map(move |give| Action::trade_with_bank(player, give, ratios.get(give), want))
    });
    let useful = |action: &Action| {
        let mut after = game.clone();
        let done = after.apply(action).is_ok();
        let left = after.player(player).hand;
        let had = |resource| hand.get(resource).min(DEVELOPMENT_COST.get(resource));
        done && Resource::ALL
            .into_iter()
            .all(|resource| left.get(resource) >= had(resource))
    };
    trades
        .into_iter()
        .find(useful)
        .unwrap_or(Action::end_turn(player))
}

/// Has `action` made by the player whose turn it is, and waits until both machines show it.
fn act(tables: &mut [Table; 2], action: Action) {
    let before = game(&tables[0]);
    ask(&mut tables[action.player.index()], action);
    step_until(tables, |tables| {
        tables.iter().all(|table| game(table) != before)
    });
}

#[test]
fn a_played_card_shows_on_every_machine() {
    let mut tables = play_to_the_clients_roll();
    let start = Instant::now();
    let play = loop {
        assert!(start.elapsed() < 3 * PATIENCE, "nobody got a card to play");
        let game = game(&tables[0]);
        if let Some(play) = card_play(&game) {
            break play;
        }
        let next = match game.phase() {
            Phase::Roll => best_roll(&game),
            _ => toward_a_card(&game),
        };
        act(&mut tables, next);
        for table in &tables {
            let quiet = |board: &BoardController| {
                let session = board.session.as_ref().expect("a game on the table");
                session.played.is_empty()
            };
            assert!(table.read(quiet), "{next:?} shows a card");
        }
    };
    act(&mut tables, play);
    let name = game(&tables[0]).player(play.player).name.clone();
    for (seat, table) in tables.iter().enumerate() {
        let own = PlayerId::from_index(seat) == play.player;
        let who = if own { "You" } else { name.as_str() };
        let caption = format!("{who} played ");
        let texts = table.texts();
        let says = texts.iter().any(|text| text.starts_with(&caption));
        assert!(says, "{caption:?} in {texts:?}");
    }
}

#[test]
fn a_refused_throw_lets_the_client_roll_again() {
    let mut tables = play_to_the_clients_roll();
    tables[1].write(|board| {
        let session = board.session.as_mut().unwrap();
        let mut refused: Move = Action::end_turn(session.state.active_player()).into();
        refused.recording = Some(Recording::from(&DiceRecording::default()));
        session.requests.push(refused);
    });
    tables[1].step();
    assert!(waits_for_its_throw(&tables[1]));
    step_until(&mut tables, |tables| !waits_for_its_throw(&tables[1]));
    tables[1].click("catan-roll");
    step_until(&mut tables, |tables| {
        tables
            .iter()
            .all(|table| game(table).phase() != Phase::Roll)
    });
}

#[test]
fn continue_on_the_win_screen_leads_host_and_client_to_the_menu() {
    let mut tables = [Table::with_models(), Table::with_models()];
    let address = host(&mut tables[0]).to_string();
    join(&mut tables[1], "Bob", &address);
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| lobby_names(table).len() == 2)
    });
    tables[0].click("lobby-start");
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| table.game().is_some())
    });
    for table in &mut tables {
        table.write(|board| board.session.as_mut().expect("checked above").state = won_game());
        table.step();
        assert!(table.texts().contains(&"Continue".to_owned()));
        assert!(!table.texts().contains(&"New game".to_owned()));
    }
    // The host leaves first, and the client still reads who won until it goes on.
    tables[0].click(CLOSE_GAME);
    for _ in 0..50 {
        tables[0].step();
        tables[1].step();
        std::thread::sleep(Duration::from_millis(1));
    }
    assert!(tables[1].centre_of(CLOSE_GAME).is_some());
    tables[1].click(CLOSE_GAME);
    for table in &mut tables {
        assert!(table.centre_of("menu-host-online").is_some());
        assert!(table.game().is_none());
        assert!(lobby(table).is_none());
        assert!(table.network().host_addr().is_none());
    }
}

#[test]
fn the_machines_load_a_started_game_together_and_never_show_the_menu() {
    let mut tables = [Table::with_models(), Table::with_models()];
    let address = host(&mut tables[0]).to_string();
    join(&mut tables[1], "Bob", &address);
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| lobby_names(table).len() == 2)
    });
    tables[0].click("lobby-start");
    step_until(&mut tables, |tables| {
        let menu = |table: &Table| table.centre_of("menu-host-online").is_some();
        assert!(!tables.iter().any(menu), "a table shows the main menu");
        tables[0].game().is_some()
    });
    // The host stands still from here, as it does while it makes its board. The client
    // starts all the same, as the host's message was already on its way.
    tables[1].step_until_the_game();
}

#[test]
fn a_player_leaves_the_lobby_to_the_menu() {
    let mut tables = [Table::new(), Table::new()];
    let address = host(&mut tables[0]).to_string();
    join(&mut tables[1], "Bob", &address);
    step_until(&mut tables, |tables| lobby_names(&tables[0]).len() == 2);
    assert!(tables[1].centre_of("lobby-leave").is_some());
    tables[1].click("lobby-leave");
    assert!(tables[1].centre_of("menu-join-online").is_some());
    step_until(&mut tables, |tables| lobby_names(&tables[0]) == ["Ann"]);
}

#[test]
fn a_refused_join_returns_to_the_form_with_the_reason() {
    let mut tables = [Table::new(), Table::new()];
    let address = host(&mut tables[0]).to_string();
    join(&mut tables[1], "Ann", &address);
    step_until(&mut tables, |tables| problem(&tables[1]).is_some());
    assert_eq!(
        problem(&tables[1]).unwrap(),
        "Someone in the lobby already has that name."
    );
    assert!(tables[1].centre_of("online-submit").is_some());
}

#[test]
fn a_host_that_does_not_answer_is_named_on_the_form() {
    // A socket nobody reads from, so the address stays silent for the whole test.
    let silent = UdpSocket::bind(localhost()).unwrap();
    let address = silent.local_addr().unwrap().to_string();
    let mut tables = [Table::new()];
    join(&mut tables[0], "Bob", &address);
    assert!(matches!(lobby(&tables[0]), Some(LobbyView::Joining { .. })));
    step_until(&mut tables, |tables| problem(&tables[0]).is_some());
    assert!(problem(&tables[0]).unwrap().contains(&address));
    tables[0].click("online-submit");
    let address = silent.local_addr().unwrap();
    assert_eq!(lobby(&tables[0]), Some(LobbyView::Joining { address }));
}

#[test]
fn an_address_that_is_none_is_refused_on_the_form() {
    let mut table = Table::new();
    join(&mut table, "Bob", "ann's pc");
    assert_eq!(
        problem(&table).unwrap(),
        "That is not an address like 192.168.1.20:7878."
    );
}

#[test]
fn hosting_on_a_port_in_use_returns_to_the_form_with_the_reason() {
    let taken = UdpSocket::bind(localhost()).unwrap();
    let address = taken.local_addr().unwrap();
    let mut table = Table::new();
    table.open_online(&Launch {
        opening: Opening::Host { address },
        name: "Ann".to_owned(),
        start_at: None,
    });
    let port = address.port();
    assert_eq!(
        problem(&table).unwrap(),
        format!("Port {port} is already in use on this machine.")
    );
    assert!(table.centre_of("online-submit").is_some());
}

#[test]
fn the_chat_reaches_every_machine_and_each_logs_the_actions() {
    let mut tables = play_to_the_clients_roll();
    tables[1].press_key(egui::Key::T);
    tables[1].type_text("hurry up");
    tables[1].press_key(egui::Key::Enter);
    let says = |table: &Table, text: &str| table.chat().iter().any(|line| line.ends_with(text));
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| says(table, ": hurry up"))
    });
    for table in &tables {
        assert!(says(table, " built a settlement"));
        assert!(says(table, " built a road"));
    }
    tables[1].click("catan-roll");
    step_until(&mut tables, |tables| {
        tables
            .iter()
            .all(|table| table.chat().iter().any(|line| line.contains(" rolled ")))
    });
}

#[test]
fn a_new_map_in_the_lobby_lies_on_every_table_and_starts_the_game() {
    let mut tables = [Table::with_models(), Table::with_models()];
    let address = host(&mut tables[0]).to_string();
    join(&mut tables[1], "Bob", &address);
    step_until(&mut tables, |tables| lobby_names(&tables[1]).len() == 2);
    let map = |table: &Table| {
        let map = |board: &BoardController| board.backdrop.as_ref().map(|backdrop| backdrop.map);
        table.read(map).expect("a board on the table")
    };
    let first = map(&tables[0]);
    step_until(&mut tables, |tables| map(&tables[1]) == first);
    assert!(tables[1].centre_of("map-new").is_none());

    tables[0].click("map-new");
    tables[0].step();
    let second = map(&tables[0]);
    assert_ne!(second, first);
    step_until(&mut tables, |tables| map(&tables[1]) == second);
    tables[0].click("lobby-start");
    step_until(&mut tables, |tables| {
        tables.iter().all(|table| table.game().is_some())
    });
    for table in &tables {
        assert_eq!(game(table).board(), &Board::from_choice(second));
    }
}
