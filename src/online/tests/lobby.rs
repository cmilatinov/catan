use crate::rules::{Board, PlayerColor};

use super::*;

fn player(name: &str, color: PlayerColor) -> LobbyPlayer {
    LobbyPlayer {
        name: name.to_string(),
        color,
    }
}

pub(super) fn join_refusal(notices: &[Notice]) -> Option<JoinRefusal> {
    notices.iter().find_map(|notice| match notice {
        Notice::JoinRefused { refusal } => Some(*refusal),
        _ => None,
    })
}

/// Joins `name` to the table's network and updates the host and the new client.
fn join_late(table: &mut Table, name: &str) -> Seated {
    let mut seated = connect(&table.network, name);
    table.settle();
    seated.notices.extend(seated.client.update());
    seated
}

#[test]
fn every_machine_sees_the_players_in_join_order_with_distinct_colors() {
    let table = Table::lobby();

    let expected = vec![
        player("Hana", PlayerColor::Red),
        player("Alice", PlayerColor::Blue),
        player("Bob", PlayerColor::Green),
    ];
    assert_eq!(table.host.lobby(), Some(expected.clone()));
    assert_eq!(table.alice.client.lobby(), Some(expected.as_slice()));
    assert_eq!(table.bob.client.lobby(), Some(expected.as_slice()));
}

#[test]
fn a_free_color_choice_reaches_every_machine() {
    let mut table = Table::lobby();

    table.alice.client.choose_color(PlayerColor::Purple);
    table.settle();

    let alice = player("Alice", PlayerColor::Purple);
    assert_eq!(table.host.lobby().expect("the lobby is open")[1], alice);
    assert_eq!(
        table.bob.client.lobby().expect("bob is in the lobby")[1],
        alice
    );
}

#[test]
fn a_taken_color_is_refused_to_its_chooser_only() {
    let mut table = Table::lobby();
    let before = table.host.lobby();
    table.take_notices();

    table.bob.client.choose_color(PlayerColor::Blue);
    table.host.choose_color(PlayerColor::Green);
    table.settle();

    let notices = table.take_notices();
    let blue_taken = Notice::ColorTaken {
        color: PlayerColor::Blue,
    };
    let green_taken = Notice::ColorTaken {
        color: PlayerColor::Green,
    };
    assert_eq!(notices.bob, vec![blue_taken]);
    assert_eq!(notices.host, vec![green_taken]);
    assert!(notices.alice.is_empty());
    assert_eq!(table.host.lobby(), before);
}

#[test]
fn an_empty_or_taken_name_is_refused() {
    let mut table = Table::lobby();

    let nameless = join_late(&mut table, " ");
    let second_alice = join_late(&mut table, "Alice");

    assert_eq!(
        join_refusal(&nameless.notices),
        Some(JoinRefusal::EmptyName)
    );
    assert_eq!(
        join_refusal(&second_alice.notices),
        Some(JoinRefusal::NameTaken)
    );
    assert_eq!(second_alice.client.lobby(), None);
    assert_eq!(table.host.lobby().expect("the lobby is open").len(), 3);
}

#[test]
fn a_fifth_player_is_refused_a_full_lobby() {
    let mut table = Table::lobby();
    let mut dana = join_late(&mut table, "Dana");
    dana.notices.extend(dana.client.update());

    let eve = join_late(&mut table, "Eve");

    assert_eq!(table.host.lobby().map(|players| players.len()), Some(4));
    assert_eq!(dana.client.lobby().map(|players| players.len()), Some(4));
    assert_eq!(join_refusal(&eve.notices), Some(JoinRefusal::LobbyFull));
}

#[test]
fn a_join_after_the_start_is_refused() {
    let mut table = Table::started();

    let late = join_late(&mut table, "Carol");
    let impostor = join_late(&mut table, "Alice");

    assert_eq!(join_refusal(&late.notices), Some(JoinRefusal::GameStarted));
    assert_eq!(join_refusal(&impostor.notices), Some(JoinRefusal::SeatHeld));
    assert_eq!(table.host_state().seats().len(), 3);
}

#[test]
fn a_player_who_leaves_or_times_out_leaves_the_lobby() {
    let mut table = Table::lobby();
    let mut dana = join_late(&mut table, "Dana");

    table.alice.client.leave();
    table.network.time_out(dana.peer);
    table.settle();
    dana.client.update();

    let expected = vec![
        player("Hana", PlayerColor::Red),
        player("Bob", PlayerColor::Green),
    ];
    assert_eq!(table.host.lobby(), Some(expected.clone()));
    assert_eq!(table.bob.client.lobby(), Some(expected.as_slice()));
    assert!(table.alice.client.has_ended());
}

#[test]
fn the_host_cannot_start_alone_but_can_with_one_other_player() {
    let network = MemoryNetwork::new();
    let mut host = Host::open(network.host(), "Hana".to_string(), MAP);
    assert_eq!(host.start(), Err(StartRefusal::PlayerCount { count: 1 }));
    assert!(host.match_state().is_none());

    let mut alice = connect(&network, "Alice");
    host.update();
    alice.client.update();
    host.start().expect("two players can start");
    assert!(host.match_state().is_some());
}

#[test]
fn the_start_gives_every_machine_the_seed_and_the_seats_in_join_order() {
    let mut table = Table::lobby();
    table.alice.client.choose_color(PlayerColor::Orange);
    table.settle();

    table.host.start().expect("three players can start");
    table.settle();

    let seats = vec![
        Seat {
            player: HOST,
            name: "Hana".to_string(),
            color: PlayerColor::Red,
        },
        Seat {
            player: ALICE,
            name: "Alice".to_string(),
            color: PlayerColor::Orange,
        },
        Seat {
            player: BOB,
            name: "Bob".to_string(),
            color: PlayerColor::Green,
        },
    ];
    let notices = table.take_notices();
    let started = Notice::Started {
        seats: seats.clone(),
    };
    assert!(notices.host.contains(&started));
    assert!(notices.alice.contains(&started));
    assert!(notices.bob.contains(&started));
    assert_eq!(table.host_state().map(), MAP);
    assert_eq!(table.host_state().seats(), seats.as_slice());
    assert_eq!(table.alice.client.seat(), Some(ALICE));
    assert_eq!(table.bob.client.seat(), Some(BOB));
    assert_eq!(table.host.start(), Err(StartRefusal::NotInLobby));
    table.assert_in_sync();
}

#[test]
fn four_players_can_start() {
    let mut table = Table::lobby();
    let mut dana = join_late(&mut table, "Dana");

    table.host.start().expect("four players can start");
    table.settle();
    dana.client.update();

    assert_eq!(table.host_state().seats().len(), 4);
    assert_eq!(dana.client.seat(), Some(PlayerId(3)));
    assert_eq!(
        dana.client.match_state().map(MatchState::game),
        Some(table.host_state().game())
    );
    table.assert_in_sync();
}

#[test]
fn everyone_in_the_lobby_sees_the_map_the_match_starts_on() {
    let mut table = Table::lobby();
    assert_eq!(table.alice.client.lobby_map(), Some(MAP));
    let map = MapChoice {
        seed: Seed(11),
        style: MapStyle::Balanced,
    };
    table.host.choose_map(map);
    table.settle();
    let late = join_late(&mut table, "Dana");
    for client in [&table.alice.client, &table.bob.client] {
        assert_eq!(client.lobby_map(), Some(map));
    }
    drop(late);

    table.host.start().expect("four players can start");
    table.settle();
    let board = Board::from_choice(map);
    assert_eq!(table.host_state().game().board(), &board);
    table.assert_in_sync();
}
