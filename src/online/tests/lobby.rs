use crate::rules::PlayerColour;

use super::*;

fn player(name: &str, colour: PlayerColour) -> LobbyPlayer {
    LobbyPlayer {
        name: name.to_string(),
        colour,
    }
}

fn join_refusal(notices: &[Notice]) -> Option<JoinRefusal> {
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
fn every_machine_sees_the_players_in_join_order_with_distinct_colours() {
    let table = Table::lobby();

    let expected = vec![
        player("Hana", PlayerColour::Red),
        player("Alice", PlayerColour::Blue),
        player("Bob", PlayerColour::Green),
    ];
    assert_eq!(table.host.lobby(), Some(expected.clone()));
    assert_eq!(table.alice.client.lobby(), Some(expected.as_slice()));
    assert_eq!(table.bob.client.lobby(), Some(expected.as_slice()));
}

#[test]
fn a_free_colour_choice_reaches_every_machine() {
    let mut table = Table::lobby();

    table.alice.client.choose_colour(PlayerColour::Purple);
    table.settle();

    let alice = player("Alice", PlayerColour::Purple);
    assert_eq!(table.host.lobby().expect("the lobby is open")[1], alice);
    assert_eq!(
        table.bob.client.lobby().expect("bob is in the lobby")[1],
        alice
    );
}

#[test]
fn a_taken_colour_is_refused_to_its_chooser_only() {
    let mut table = Table::lobby();
    let before = table.host.lobby();
    table.take_notices();

    table.bob.client.choose_colour(PlayerColour::Blue);
    table.host.choose_colour(PlayerColour::Green);
    table.settle();

    let notices = table.take_notices();
    let blue_taken = Notice::ColourTaken {
        colour: PlayerColour::Blue,
    };
    let green_taken = Notice::ColourTaken {
        colour: PlayerColour::Green,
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
        player("Hana", PlayerColour::Red),
        player("Bob", PlayerColour::Green),
    ];
    assert_eq!(table.host.lobby(), Some(expected.clone()));
    assert_eq!(table.bob.client.lobby(), Some(expected.as_slice()));
    assert!(table.alice.client.has_ended());
}

#[test]
fn the_host_cannot_start_alone_but_can_with_one_other_player() {
    let network = MemoryNetwork::new();
    let mut host = Host::open(network.host(), "Hana".to_string());
    assert_eq!(
        host.start(SEED),
        Err(StartRefusal::PlayerCount { count: 1 })
    );
    assert!(host.match_state().is_none());

    let mut alice = connect(&network, "Alice");
    host.update();
    alice.client.update();
    host.start(SEED).expect("two players can start");
    assert!(host.match_state().is_some());
}

#[test]
fn the_start_gives_every_machine_the_seed_and_the_seats_in_join_order() {
    let mut table = Table::lobby();
    table.alice.client.choose_colour(PlayerColour::Orange);
    table.settle();

    table.host.start(SEED).expect("three players can start");
    table.settle();

    let seats = vec![
        Seat {
            player: HOST,
            name: "Hana".to_string(),
            colour: PlayerColour::Red,
        },
        Seat {
            player: ALICE,
            name: "Alice".to_string(),
            colour: PlayerColour::Orange,
        },
        Seat {
            player: BOB,
            name: "Bob".to_string(),
            colour: PlayerColour::Green,
        },
    ];
    let notices = table.take_notices();
    let started = Notice::Started {
        seats: seats.clone(),
    };
    assert!(notices.host.contains(&started));
    assert!(notices.alice.contains(&started));
    assert!(notices.bob.contains(&started));
    assert_eq!(table.host_state().seed(), SEED);
    assert_eq!(table.host_state().seats(), seats.as_slice());
    assert_eq!(table.alice.client.seat(), Some(ALICE));
    assert_eq!(table.bob.client.seat(), Some(BOB));
    assert_eq!(table.host.start(SEED), Err(StartRefusal::NotInLobby));
    table.assert_in_sync();
}

#[test]
fn four_players_can_start() {
    let mut table = Table::lobby();
    let mut dana = join_late(&mut table, "Dana");

    table.host.start(SEED).expect("four players can start");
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
