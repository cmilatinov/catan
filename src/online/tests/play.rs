use crate::rules::{Phase, Rejection};

use super::*;

#[test]
fn setup_and_a_turn_end_with_every_game_equal() {
    let mut table = Table::started();

    table.play_setup();
    assert_eq!(table.host_state().game().phase(), Phase::Roll);
    let active = table.host_state().game().active_player();
    table.request(roll(active), Some(recording(b"tumble")));
    table.settle();
    if table.host_state().game().phase() == Phase::Main {
        table.request(Action::end_turn(active), None);
        table.settle();
    }

    table.assert_in_sync();
    let notices = table.take_notices();
    for machine in [&notices.host, &notices.alice, &notices.bob] {
        assert!(refusals(machine).is_empty());
        assert_eq!(applied(machine), table.host_state().log());
    }
}

#[test]
fn a_roll_relays_its_recording_to_every_machine() {
    let mut table = Table::started();
    table.play_setup();
    table.take_notices();
    let active = table.host_state().game().active_player();

    table.request(roll(active), Some(recording(&[3, 1, 4, 1, 5])));
    table.settle();

    let notices = table.take_notices();
    for machine in [&notices.host, &notices.alice, &notices.bob] {
        let rolls = applied(machine);
        assert_eq!(rolls.len(), 1);
        assert_eq!(rolls[0].action, roll(active));
        assert_eq!(rolls[0].recording, Some(recording(&[3, 1, 4, 1, 5])));
    }
    table.assert_in_sync();
}

#[test]
fn a_rules_refusal_reaches_its_sender_only() {
    let mut table = Table::started();
    let corner = table.host_state().game().legal_corners()[0];

    table
        .bob
        .client
        .request_action(Action::place_settlement(BOB, corner), None);
    table.settle();

    let notices = table.take_notices();
    assert_eq!(
        refusals(&notices.bob),
        vec![ActionRefusal::Rules(Rejection::NotYourTurn {
            active: HOST
        })]
    );
    assert!(notices.host.is_empty());
    assert!(notices.alice.is_empty());
    assert!(table.host_state().log().is_empty());
    table.assert_in_sync();
}

#[test]
fn an_action_for_another_seat_is_refused_to_its_sender_only() {
    let mut table = Table::started();
    let corner = table.host_state().game().legal_corners()[0];

    table
        .alice
        .client
        .request_action(Action::place_settlement(HOST, corner), None);
    table.settle();

    let notices = table.take_notices();
    assert_eq!(refusals(&notices.alice), vec![ActionRefusal::NotYourSeat]);
    assert!(notices.host.is_empty());
    assert!(notices.bob.is_empty());
    assert!(table.host_state().log().is_empty());
}

#[test]
fn requests_from_two_clients_apply_in_host_order_everywhere() {
    let mut table = Table::started();
    // Hana places first; then Alice, then Bob.
    for _ in 0..2 {
        let step = table.host_state().game().phase().setup_step().unwrap();
        table.request(setup_action(table.host_state(), step), None);
        table.settle();
    }
    table.take_notices();
    // Alice's settlement and road, then Bob's settlement, all sent before the host
    // handles any: Bob's is legal only once Alice's two have been applied.
    let mut after_alice = table.host_state().clone();
    let mut expected = Vec::new();
    for player in [ALICE, ALICE, BOB] {
        let step = after_alice.game().phase().setup_step().unwrap();
        let action = setup_action(&after_alice, step);
        assert_eq!(action.player, player);
        let sequenced = SequencedAction {
            sequence: after_alice.next_sequence(),
            action,
            recording: None,
        };
        after_alice
            .apply(sequenced.clone())
            .expect("a legal setup step");
        expected.push(sequenced);
    }

    table.alice.client.request_action(expected[0].action, None);
    table.alice.client.request_action(expected[1].action, None);
    table.bob.client.request_action(expected[2].action, None);
    table.settle();

    let notices = table.take_notices();
    for machine in [&notices.host, &notices.alice, &notices.bob] {
        assert_eq!(applied(machine), expected);
        assert!(refusals(machine).is_empty());
    }
    table.assert_in_sync();
}

#[test]
fn messages_survive_serialization() {
    let table = Table::started();
    let state = table.host_state();
    let host_message = HostMessage::CatchUp {
        name: "Alice".to_string(),
        map: state.map(),
        seats: state.seats().to_vec(),
        log: vec![SequencedAction {
            sequence: 0,
            action: roll(HOST),
            recording: Some(recording(b"dice")),
        }],
        dropped: vec![ALICE],
    };
    let client_message = ClientMessage::RequestAction {
        action: roll(ALICE),
        recording: Some(recording(b"dice")),
    };

    let host_json = serde_json::to_string(&host_message).expect("serializes");
    let client_json = serde_json::to_string(&client_message).expect("serializes");

    assert_eq!(
        serde_json::from_str::<HostMessage>(&host_json).expect("deserializes"),
        host_message
    );
    assert_eq!(
        serde_json::from_str::<ClientMessage>(&client_json).expect("deserializes"),
        client_message
    );
}

#[test]
fn a_message_reaches_every_machine_with_its_sender() {
    let mut table = Table::started();
    table.alice.client.say(" hello ".to_owned());
    table.host.say("x".repeat(MESSAGE_MAX_CHARS + 50));
    table.host.say("   ".to_owned());
    table.settle();
    let notices = table.take_notices();
    let expected = [
        Notice::Said {
            player: HOST,
            text: "x".repeat(MESSAGE_MAX_CHARS),
        },
        Notice::Said {
            player: ALICE,
            text: "hello".to_owned(),
        },
    ];
    for heard in [&notices.host, &notices.alice, &notices.bob] {
        assert_eq!(heard.len(), expected.len());
        assert!(expected.iter().all(|said| heard.contains(said)));
    }
}
