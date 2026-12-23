//! Sessions whose players have accounts, as over Steam. Alice's account is 1 and Bob's 2.

use crate::rules::PlayerColor;

use super::lobby::join_refusal;
use super::*;

const ALICE_ACCOUNT: AccountId = AccountId(1);
const BOB_ACCOUNT: AccountId = AccountId(2);
const NEW_ACCOUNT: AccountId = AccountId(3);

/// A lobby hosted by Hana that `alice` and `bob` asked to join under these names.
fn lobby_of(alice: &str, bob: &str) -> Table {
    let network = MemoryNetwork::new();
    let alice = join(network.connect_as(ALICE_ACCOUNT), alice);
    let bob = join(network.connect_as(BOB_ACCOUNT), bob);
    Table::hosted(network, alice, bob)
}

fn started_as(alice: &str, bob: &str) -> Table {
    let mut table = lobby_of(alice, bob);
    table.host.start().expect("three players can start");
    table.settle();
    table.take_notices();
    table
}

/// Joins `name` with `account` and updates the host and the new client.
fn join_late(table: &mut Table, account: AccountId, name: &str) -> Seated {
    let mut seated = join(table.network.connect_as(account), name);
    table.settle();
    seated.notices.extend(seated.client.update());
    seated
}

fn lobby_names(table: &Table) -> Vec<String> {
    let players = table.host.lobby().expect("the lobby is open");
    players.into_iter().map(|player| player.name).collect()
}

/// The lines of the lobby that `client` takes for its own, by name as the lobby screen does.
fn own_lines(client: &Client<MemoryTransport>) -> Vec<LobbyPlayer> {
    let players = client.lobby().expect("the client is in the lobby");
    let own = players.iter().filter(|player| player.name == client.name());
    own.cloned().collect()
}

#[test]
fn a_taken_name_gets_a_number_and_each_client_knows_its_own_line() {
    let mut table = lobby_of("Hana", "Hana");
    assert_eq!(lobby_names(&table), ["Hana", "Hana 2", "Hana 3"]);

    // A color only Bob asked for shows which line is his.
    table.bob.client.choose_color(PlayerColor::Orange);
    table.settle();
    let own = |name: &str, color| {
        vec![LobbyPlayer {
            name: name.to_owned(),
            color,
        }]
    };
    let alice = own("Hana 2", PlayerColor::Blue);
    let bob = own("Hana 3", PlayerColor::Orange);
    assert_eq!(own_lines(&table.alice.client), alice);
    assert_eq!(own_lines(&table.bob.client), bob);

    table.host.start().expect("three players can start");
    table.settle();
    assert_eq!(table.alice.client.seat(), Some(ALICE));
    assert_eq!(table.bob.client.seat(), Some(BOB));
    table.assert_in_sync();
}

#[test]
fn a_numbered_name_keeps_to_the_longest_name_a_screen_shows() {
    let longest = "é".repeat(NAME_MAX_CHARS);
    let table = lobby_of(&longest, &longest);

    let numbered = "é".repeat(NAME_MAX_CHARS - 2) + " 2";
    assert_eq!(lobby_names(&table), ["Hana", &longest, &numbered]);
    assert_eq!(table.bob.client.name(), numbered);
}

#[test]
fn a_returning_account_gets_its_dropped_seat_under_a_new_name() {
    let mut table = started_as("Alice", "Bob");
    table.network.time_out(table.alice.peer);
    table.settle();

    table.alice = join_late(&mut table, ALICE_ACCOUNT, "Alicia");
    table.settle();

    assert_eq!(table.alice.client.seat(), Some(ALICE));
    assert_eq!(table.alice.client.name(), "Alice");
    assert!(table.host.dropped().is_empty());
    table.play_setup();
    table.assert_in_sync();
}

#[test]
fn dropped_players_who_share_a_name_each_get_their_own_seat() {
    let mut table = started_as("Ann", "Ann");
    table.network.time_out(table.alice.peer);
    table.network.time_out(table.bob.peer);
    table.settle();
    assert_eq!(table.host.dropped(), [ALICE, BOB]);

    // Bob comes back first, asking for the name on Alice's seat.
    table.bob = join_late(&mut table, BOB_ACCOUNT, "Ann");
    assert_eq!(table.bob.client.seat(), Some(BOB));
    assert_eq!(table.host.dropped(), [ALICE]);

    table.alice = join_late(&mut table, ALICE_ACCOUNT, "Ann");
    table.settle();
    assert_eq!(table.alice.client.seat(), Some(ALICE));
    assert!(table.host.dropped().is_empty());
    table.assert_in_sync();
}

#[test]
fn an_account_without_a_seat_is_told_the_game_has_started() {
    let mut table = started_as("Alice", "Bob");
    table.network.time_out(table.alice.peer);
    table.settle();

    // Not even the name on a dropped seat gets another account in.
    for name in ["Carol", "Alice"] {
        let late = join_late(&mut table, NEW_ACCOUNT, name);
        assert_eq!(join_refusal(&late.notices), Some(JoinRefusal::GameStarted));
    }
    assert_eq!(table.host.dropped(), [ALICE]);
}

#[test]
fn an_account_whose_old_connection_still_holds_its_place_is_told_to_wait() {
    let mut table = lobby_of("Alice", "Bob");
    let again = join_late(&mut table, ALICE_ACCOUNT, "Alice");
    assert_eq!(join_refusal(&again.notices), Some(JoinRefusal::SeatHeld));
    assert_eq!(lobby_names(&table), ["Hana", "Alice", "Bob"]);

    table.host.start().expect("three players can start");
    table.settle();
    let again = join_late(&mut table, ALICE_ACCOUNT, "Alice");
    assert_eq!(join_refusal(&again.notices), Some(JoinRefusal::SeatHeld));
    assert_eq!(table.alice.client.seat(), Some(ALICE));
}
