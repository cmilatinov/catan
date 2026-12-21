use super::*;

/// Plays the first `steps` setup placements.
fn play_steps(table: &mut Table, steps: u32) {
    for _ in 0..steps {
        let step = table.host_state().game().phase().setup_step().unwrap();
        table.request(setup_action(table.host_state(), step), None);
        table.settle();
    }
}

/// Times Alice's connection out and lets the host and Bob see it.
fn drop_alice(table: &mut Table) {
    table.network.time_out(table.alice.peer);
    table.settle();
}

/// Connects a fresh client named Alice in place of the dropped one.
fn rejoin_alice(table: &mut Table) {
    table.alice = connect(&table.network, "Alice");
    table.settle();
}

#[test]
fn a_timed_out_seat_pauses_the_match_and_the_host_refuses_actions() {
    let mut table = Table::started();
    play_steps(&mut table, 2);
    table.take_notices();

    drop_alice(&mut table);
    let paused = Notice::Paused {
        dropped: vec![ALICE],
    };
    let notices = table.take_notices();
    assert_eq!(notices.host, vec![paused.clone()]);
    assert_eq!(notices.bob, vec![paused]);
    assert_eq!(table.host.dropped(), vec![ALICE]);
    assert_eq!(table.bob.client.dropped(), &[ALICE]);

    let corner = table.host_state().game().legal_corners()[0];
    table
        .host
        .request_action(Action::place_settlement(ALICE, corner), None);
    table.bob.client.request_action(Action::end_turn(BOB), None);
    table.settle();

    let notices = table.take_notices();
    assert_eq!(refusals(&notices.host), vec![ActionRefusal::Paused]);
    assert_eq!(refusals(&notices.bob), vec![ActionRefusal::Paused]);
    assert_eq!(table.host_state().log().len(), 2);
}

#[test]
fn a_rejoin_by_name_replays_the_log_to_an_equal_state_and_resumes() {
    let mut table = Table::started();
    play_steps(&mut table, 3);
    drop_alice(&mut table);
    table.take_notices();

    rejoin_alice(&mut table);

    let notices = table.take_notices();
    assert_eq!(table.alice.client.seat(), Some(ALICE));
    assert!(notices.alice.contains(&Notice::CaughtUp {
        seats: table.host_state().seats().to_vec(),
    }));
    for machine in [&notices.host, &notices.alice, &notices.bob] {
        assert!(machine.contains(&Notice::Resumed));
    }
    assert!(table.host.dropped().is_empty());
    assert_eq!(table.alice.client.match_state(), table.host.match_state());
    table.assert_in_sync();

    table.play_setup();
    table.assert_in_sync();
}

#[test]
fn a_rejoin_while_another_seat_is_away_stays_paused() {
    let mut table = Table::started();
    play_steps(&mut table, 2);
    drop_alice(&mut table);
    table.network.time_out(table.bob.peer);
    table.settle();

    rejoin_alice(&mut table);

    assert_eq!(table.host.dropped(), vec![BOB]);
    assert_eq!(table.alice.client.dropped(), &[BOB]);
    assert_eq!(table.alice.client.match_state(), table.host.match_state());
}

#[test]
fn a_seated_name_cannot_take_over_a_connected_seat() {
    let mut table = Table::started();

    let mut impostor = connect(&table.network, "Bob");
    table.settle();
    impostor.notices.extend(impostor.client.update());

    assert!(impostor.notices.contains(&Notice::JoinRefused {
        refusal: JoinRefusal::GameStarted,
    }));
    assert!(table.host.dropped().is_empty());
    assert_eq!(table.bob.client.seat(), Some(BOB));
}

#[test]
fn the_host_quitting_ends_the_match_on_every_client() {
    let mut table = Table::started();
    play_steps(&mut table, 2);
    table.take_notices();

    table.host.quit();
    table.settle();

    let ended = Notice::Ended {
        reason: EndReason::HostLeft,
    };
    let notices = table.take_notices();
    for machine in [&notices.host, &notices.alice, &notices.bob] {
        assert_eq!(machine, &vec![ended.clone()]);
    }
    assert!(table.alice.client.has_ended());
    assert!(table.bob.client.has_ended());
    assert!(table.host.match_state().is_none());
}

#[test]
fn losing_the_host_connection_ends_the_match() {
    let mut table = Table::started();

    table.network.close_host();
    table.settle();

    let notices = table.take_notices();
    let ended = Notice::Ended {
        reason: EndReason::HostLeft,
    };
    assert_eq!(notices.alice, vec![ended.clone()]);
    assert_eq!(notices.bob, vec![ended]);
}
