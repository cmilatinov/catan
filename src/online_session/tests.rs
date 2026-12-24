//! Sessions over the engine's network on localhost, driven through their public calls.

use std::time::{Duration, Instant};

use calyx_engine::context::GameContext;
use calyx_engine::test_support::test_game_context;

use crate::rules::{MapStyle, Rejection, Seed, SetupStep};

use super::*;

/// How long a test waits for the machines to reach a state before it fails.
const PATIENCE: Duration = Duration::from_secs(10);
const MAP: MapChoice = MapChoice {
    seed: Seed(7),
    style: MapStyle::Random,
};

/// One machine: its engine context, its session and the events it reported.
struct Machine {
    context: GameContext,
    session: OnlineSession,
    events: Vec<OnlineEvent>,
}

impl Machine {
    fn open(
        open: impl FnOnce(&mut Network) -> Result<OnlineSession, OpenError>,
    ) -> Result<Self, OpenError> {
        let mut context = test_game_context();
        Ok(Self {
            session: open(&mut context.resources.network)?,
            context,
            events: Vec::new(),
        })
    }

    fn host() -> Self {
        let address = "127.0.0.1:0".parse().unwrap();
        Self::open(|network| OnlineSession::host(network, address, "Ann".to_owned(), MAP))
            .expect("the host binds a localhost socket")
    }

    fn join(host: &Self, name: &str) -> Self {
        let network = &host.context.resources.network;
        let address = network.host_addr().expect("the host is hosting");
        Self::open(|network| OnlineSession::join(network, address, name.to_owned()))
            .expect("the client binds a socket")
    }

    /// Ann hosting for her Steam friends, over a localhost socket in place of Steam.
    fn steam_host() -> Self {
        let address = "127.0.0.1:0".parse().unwrap();
        Self::open(|network| {
            network.host(address).expect("a localhost socket");
            Ok(OnlineSession::steam_host("Ann".to_owned(), MAP))
        })
        .expect("opened above")
    }

    /// A Steam friend joining the host at `address`, over a socket in place of Steam.
    fn steam_guest(address: SocketAddr, name: &str) -> Self {
        Self::open(|network| {
            network.connect(address).expect("a socket");
            Ok(OnlineSession::steam_guest(name.to_owned()))
        })
        .expect("opened above")
    }

    fn update(&mut self) {
        self.context.update();
        let resources = &mut self.context.resources;
        let elapsed = resources.time.static_duration();
        let events = self.session.update(&mut resources.network, elapsed);
        self.events.extend(events);
    }

    /// One frame `elapsed` after the last, without waiting for it.
    fn update_after(&mut self, elapsed: Duration) {
        let resources = &mut self.context.resources;
        resources.time.advance_by(elapsed.as_secs_f64());
        resources.network.update(&mut resources.time);
        let events = self.session.update(&mut resources.network, elapsed);
        self.events.extend(events);
    }

    fn leave(self) {
        let mut context = self.context;
        self.session.leave(&mut context.resources.network);
    }

    /// The game and seat the machine took over with.
    fn began(&self) -> Option<(&GameState, PlayerId)> {
        self.events.iter().find_map(|event| match event {
            OnlineEvent::Began { game, seat } => Some((&**game, *seat)),
            _ => None,
        })
    }

    fn applied(&self) -> Vec<Action> {
        self.events
            .iter()
            .filter_map(|event| match event {
                OnlineEvent::Applied { action, .. } => Some(*action),
                _ => None,
            })
            .collect()
    }
}

/// Updates every machine until `done` holds, failing the test past [`PATIENCE`].
fn update_until(machines: &mut [Machine], done: impl Fn(&[Machine]) -> bool) {
    let start = Instant::now();
    while !done(machines) {
        assert!(start.elapsed() < PATIENCE, "the machines never got there");
        machines.iter_mut().for_each(Machine::update);
        std::thread::sleep(Duration::from_millis(1));
    }
}

fn lobby_size(machine: &Machine) -> usize {
    machine.session.lobby().map_or(0, |players| players.len())
}

/// Ann hosting with Bob and Cleo, seated in that order, with the match started.
fn started() -> Vec<Machine> {
    let mut machines = vec![Machine::host()];
    for name in ["Bob", "Cleo"] {
        let size = machines.len() + 1;
        machines.push(Machine::join(&machines[0], name));
        update_until(&mut machines, |machines| {
            machines.iter().all(|machine| lobby_size(machine) == size)
        });
    }
    machines[0].session.start().expect("three players");
    update_until(&mut machines, |machines| {
        machines.iter().all(|machine| machine.began().is_some())
    });
    machines
}

/// The active player's next setup placement in `game`, with the first legal pick.
fn placement(game: &GameState) -> Action {
    let player = game.active_player();
    match game.phase().setup_step().expect("setup goes on") {
        SetupStep::Settlement => Action::place_settlement(player, game.legal_corners()[0]),
        SetupStep::Road { .. } => Action::place_road(player, game.legal_edges()[0]),
    }
}

fn game(machine: &Machine) -> &GameState {
    machine.session.match_state().expect("a match").game()
}

#[test]
fn every_machine_begins_with_its_own_seat_and_the_players_names() {
    let machines = started();
    for (index, machine) in machines.iter().enumerate() {
        let (game, seat) = machine.began().unwrap();
        assert_eq!(seat, PlayerId::from_index(index));
        assert_eq!(machine.session.seat(), Some(seat));
        let names: Vec<&str> = game.players().iter().map(|p| p.name.as_str()).collect();
        assert_eq!(names, ["Ann", "Bob", "Cleo"]);
    }
    assert!(machines[0].session.is_host());
}

#[test]
fn a_requested_action_comes_back_on_every_machine_with_its_recording() {
    let mut machines = started();
    let action = placement(game(&machines[0]));
    let recording = Some(Recording {
        bytes: vec![7; 20_000],
    });
    machines[0].session.request(action, recording.clone());
    // A double click before the answer asks for nothing more.
    machines[0].session.request(action, None);
    update_until(&mut machines, |machines| {
        machines.iter().all(|machine| !machine.applied().is_empty())
    });
    for machine in &machines {
        assert_eq!(machine.applied(), [action]);
        assert_eq!(
            machine.events.last(),
            Some(&OnlineEvent::Applied {
                action,
                recording: recording.clone(),
            })
        );
    }
}

#[test]
fn a_refusal_comes_back_and_frees_the_next_request() {
    let mut machines = started();
    let bob = PlayerId(1);
    let corner = game(&machines[0]).legal_corners()[0];
    let early = Action::place_settlement(bob, corner);
    for refusals in 1..=2 {
        machines[1].session.request(early, None);
        update_until(&mut machines, |machines| {
            let refused = |event: &&OnlineEvent| matches!(event, OnlineEvent::Refused { .. });
            machines[1].events.iter().filter(refused).count() == refusals
        });
    }
    assert_eq!(
        machines[1].events.last(),
        Some(&OnlineEvent::Refused {
            action: early,
            refusal: ActionRefusal::Rules(Rejection::NotYourTurn {
                active: PlayerId(0),
            }),
        })
    );
    assert!(machines[2].applied().is_empty());
}

#[test]
fn a_player_who_rejoins_takes_over_the_game_so_far() {
    let mut machines = started();
    let action = placement(game(&machines[0]));
    machines[0].session.request(action, None);
    update_until(&mut machines, |machines| !machines[2].applied().is_empty());
    machines.pop().unwrap().leave();
    update_until(&mut machines, |machines| {
        machines
            .iter()
            .all(|machine| machine.session.dropped() == [PlayerId(2)])
    });

    machines.push(Machine::join(&machines[0], "Cleo"));
    update_until(&mut machines, |machines| machines[2].began().is_some());
    let (taken_over, seat) = machines[2].began().unwrap();
    assert_eq!(seat, PlayerId(2));
    assert_eq!(taken_over, game(&machines[0]));
    assert!(machines[2].applied().is_empty());

    // The game goes on, with the player who came back in it.
    update_until(&mut machines, |machines| {
        let resumed = |machine: &Machine| machine.session.dropped().is_empty();
        machines.iter().all(resumed)
    });
    let next = placement(game(&machines[0]));
    machines[0].session.request(next, None);
    update_until(&mut machines, |machines| machines[2].applied() == [next]);
}

#[test]
fn a_rejoin_before_the_host_noticed_the_drop_is_told_to_try_again() {
    let mut machines = started();
    machines.push(Machine::join(&machines[0], "Cleo"));
    update_until(&mut machines, |machines| {
        machines[3].session.ending().is_some()
    });
    let ending = machines[3].session.ending().unwrap();
    assert_eq!(
        ending,
        Ending::Refused {
            refusal: JoinRefusal::SeatHeld,
        }
    );
    assert!(ending.to_string().ends_with("Try again in 15 seconds."));
}

#[test]
fn a_session_says_why_it_ended() {
    let mut machines = started();
    let late = Machine::join(&machines[0], "Dana");
    machines.push(late);
    update_until(&mut machines, |machines| {
        machines[3].session.ending().is_some()
    });
    assert_eq!(
        machines[3].session.ending(),
        Some(Ending::Refused {
            refusal: JoinRefusal::GameStarted,
        })
    );

    machines.remove(0).leave();
    let clients = &mut machines[..2];
    update_until(clients, |clients| {
        let over = |client: &Machine| client.session.ending().is_some();
        clients.iter().all(over)
    });
    for client in clients {
        assert_eq!(client.session.ending(), Some(Ending::HostLeft));
    }
}

#[test]
fn a_join_outlasts_a_first_frame_longer_than_the_connection_timeout() {
    let host = Machine::host();
    let address = host.context.resources.network.host_addr().unwrap();
    let launch = Launch {
        opening: Opening::Join { address },
        name: "Bob".to_owned(),
        start_at: None,
    };
    let mut client = Machine::open(|network| launch.open(network, &mut Steam::default(), MAP))
        .expect("the client binds a socket");
    client.update_after(Duration::from_secs(40));
    assert_eq!(client.session.ending(), None);

    let mut machines = [host, client];
    update_until(&mut machines, |machines| {
        machines.iter().all(|machine| lobby_size(machine) == 2)
    });
    assert_eq!(machines[1].session.ending(), None);
}

#[test]
fn a_host_that_never_answers_is_reported_within_ten_seconds() {
    // Holding the port keeps every other host off it.
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = silent.local_addr().unwrap();
    let mut machine =
        Machine::open(|network| OnlineSession::join(network, address, "Bob".to_owned()))
            .expect("the client binds a socket");
    let frame = Duration::from_millis(100);
    let mut waited = Duration::ZERO;
    while machine.session.ending().is_none() {
        assert!(waited < Duration::from_secs(10), "the join never gave up");
        machine.update_after(frame);
        waited += frame;
    }
    assert_eq!(machine.events, []);
    let ending = machine.session.ending().unwrap();
    assert_eq!(ending, Ending::Unreachable { address });
    assert_eq!(
        ending.to_string(),
        format!("Could not reach a host at {address}.")
    );
}

#[test]
fn steam_friends_with_one_name_are_told_apart() {
    let host = Machine::steam_host();
    let address = host.context.resources.network.host_addr().unwrap();
    let mut machines = vec![host];
    for size in 2..=3 {
        machines.push(Machine::steam_guest(address, "Ann"));
        update_until(&mut machines, |machines| {
            machines.iter().all(|machine| lobby_size(machine) == size)
        });
    }
    let own = |machine: &Machine| machine.session.lobby_player().unwrap().name;
    let names: Vec<_> = machines.iter().map(own).collect();
    assert_eq!(names, ["Ann", "Ann 2", "Ann 3"]);
}

#[test]
fn a_steam_join_waits_for_the_engine_to_give_up() {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let mut machine = Machine::steam_guest(silent.local_addr().unwrap(), "Bob");
    let frame = Duration::from_millis(100);
    let mut waited = Duration::ZERO;
    while machine.session.ending().is_none() {
        assert!(waited < Duration::from_secs(60), "the join never gave up");
        machine.update_after(frame);
        waited += frame;
    }
    assert!(waited > JOIN_PATIENCE, "gave up after {waited:?}");
    assert_eq!(machine.session.ending(), Some(Ending::LobbyUnreachable));
}

#[test]
fn a_host_whose_steam_lobby_does_not_open_is_told() {
    // As in the engine, the network no longer hosts when it reports the loss.
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = silent.local_addr().unwrap();
    let mut machine = Machine::open(|network| {
        network.connect(address).expect("a socket");
        Ok(OnlineSession::steam_host("Ann".to_owned(), MAP))
    })
    .unwrap();
    assert_eq!(lobby_size(&machine), 1);
    machine.update_after(Duration::from_secs(40));
    assert_eq!(machine.session.ending(), Some(Ending::LobbyNotOpened));
}

#[test]
fn steam_that_is_not_running_opens_no_session() {
    let host = Machine::open(|network| {
        OnlineSession::host_steam(network, &Steam::default(), "Ann".to_owned(), MAP)
    });
    let error = host.err().expect("no Steam in tests").to_string();
    assert_eq!(error, "Could not play over Steam: Steam is unavailable.");
}

#[test]
fn an_address_already_taken_cannot_host() {
    let host = Machine::host();
    let taken = host.context.resources.network.host_addr().unwrap();
    let opened =
        Machine::open(|network| OnlineSession::host(network, taken, "Ann".to_owned(), MAP));
    let error = opened.err().expect("the address is taken").to_string();
    let port = taken.port();
    assert_eq!(
        error,
        format!("Port {port} is already in use on this machine.")
    );
}
