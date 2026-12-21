//! Matches over the engine's network: a host and two clients, each with its own engine
//! context and UDP socket on localhost, driven through their public calls.

use std::net::SocketAddr;
use std::time::{Duration, Instant};

use calyx_engine::context::GameContext;
use calyx_engine::net::Network;
use calyx_engine::test_support::test_game_context;

use crate::rules::Action;

use super::super::tests::{setup_action, ALICE, BOB, HOST, SEED};
use super::super::{ActionRefusal, Client, EndReason, Host, MatchState, Notice};
use super::EngineTransport;

/// How long a test waits for the machines to reach a state before it fails.
const PATIENCE: Duration = Duration::from_secs(10);

/// One engine context and the match machine running on it, with what it reported.
struct Machine<M> {
    context: GameContext,
    machine: M,
    notices: Vec<Notice>,
}

impl Machine<Host<EngineTransport>> {
    fn host(name: &str) -> Self {
        let mut context = test_game_context();
        let localhost: SocketAddr = "127.0.0.1:0".parse().expect("a socket address");
        context
            .resources
            .network
            .host(localhost)
            .expect("the host binds a localhost UDP socket");
        Self {
            context,
            machine: Host::open(EngineTransport::new(), name.to_string()),
            notices: Vec::new(),
        }
    }

    fn address(&self) -> SocketAddr {
        self.context
            .resources
            .network
            .host_addr()
            .expect("the host is hosting")
    }

    /// Runs one frame: the engine's network, the exchange, then the match.
    fn pump(&mut self) {
        self.context.update();
        let network = &mut self.context.resources.network;
        self.machine.transport_mut().exchange(network);
        self.notices.extend(self.machine.update());
    }

    fn state(&self) -> &MatchState {
        self.machine
            .match_state()
            .expect("the host's match started")
    }
}

impl Machine<Client<EngineTransport>> {
    fn join(host: SocketAddr, name: &str) -> Self {
        let mut context = test_game_context();
        context
            .resources
            .network
            .connect(host)
            .expect("the client binds a UDP socket");
        Self {
            context,
            machine: Client::join(EngineTransport::new(), name.to_string()),
            notices: Vec::new(),
        }
    }

    fn pump(&mut self) {
        self.context.update();
        let network = &mut self.context.resources.network;
        self.machine.transport_mut().exchange(network);
        self.notices.extend(self.machine.update());
    }

    fn state(&self) -> Option<&MatchState> {
        self.machine.match_state()
    }
}

impl<M> Machine<M> {
    /// Drops this machine's session, as quitting the game would: the engine tells the
    /// other end at once.
    fn leave_network(&mut self) {
        self.context.resources.network = Network::default();
    }
}

/// A host named Hana and two clients, Alice and Bob, each on its own engine network.
struct Table {
    host: Machine<Host<EngineTransport>>,
    alice: Machine<Client<EngineTransport>>,
    bob: Machine<Client<EngineTransport>>,
}

impl Table {
    /// Alice joins before Bob, so the seats follow that order.
    fn lobby() -> Self {
        let mut host = Machine::host("Hana");
        let mut alice = Machine::join(host.address(), "Alice");
        let start = Instant::now();
        while lobby_size(&host) < 2 {
            assert!(start.elapsed() < PATIENCE, "Alice never joined");
            host.pump();
            alice.pump();
            std::thread::sleep(Duration::from_millis(1));
        }
        let mut table = Self {
            bob: Machine::join(host.address(), "Bob"),
            host,
            alice,
        };
        table.pump_until(|table| {
            lobby_size(&table.host) == 3
                && [&table.alice, &table.bob]
                    .iter()
                    .all(|client| client.machine.lobby().map(<[_]>::len) == Some(3))
        });
        table
    }

    fn started() -> Self {
        let mut table = Self::lobby();
        table
            .host
            .machine
            .start(SEED)
            .expect("three players can start");
        table.pump_until(|table| table.alice.state().is_some() && table.bob.state().is_some());
        table
    }

    fn pump(&mut self) {
        self.host.pump();
        self.alice.pump();
        self.bob.pump();
    }

    /// Pumps every machine until `done` holds, failing the test past [`PATIENCE`].
    fn pump_until(&mut self, done: impl Fn(&Self) -> bool) {
        let start = Instant::now();
        while !done(self) {
            assert!(start.elapsed() < PATIENCE, "the machines never got there");
            self.pump();
            std::thread::sleep(Duration::from_millis(1));
        }
    }

    /// Requests the active seat's next setup placement from the machine holding it.
    fn request_setup_step(&mut self) {
        let state = self.host.state();
        let step = state.game().phase().setup_step().expect("setup goes on");
        let action = setup_action(state, step);
        match action.player {
            HOST => self.host.machine.request_action(action, None),
            ALICE => self.alice.machine.request_action(action, None),
            BOB => self.bob.machine.request_action(action, None),
            other => panic!("no machine holds seat {other:?}"),
        }
    }

    /// Plays setup placements until the log holds `count` actions on every machine.
    fn play_setup_to(&mut self, count: usize) {
        while self.host.state().log().len() < count {
            let next = self.host.state().log().len() + 1;
            self.request_setup_step();
            self.pump_until(|table| table.logs_reach(next));
        }
    }

    fn logs_reach(&self, count: usize) -> bool {
        self.host.state().log().len() == count
            && [&self.alice, &self.bob]
                .iter()
                .all(|client| client.state().map(|s| s.log().len()) == Some(count))
    }

    fn assert_in_sync(&self) {
        let host = self.host.state();
        for client in [&self.alice, &self.bob] {
            let state = client.state().expect("the client's match started");
            assert_eq!(
                state.game(),
                host.game(),
                "{}'s game",
                client.machine.name()
            );
            assert_eq!(state, host, "{}'s match", client.machine.name());
        }
    }
}

fn lobby_size(host: &Machine<Host<EngineTransport>>) -> usize {
    host.machine.lobby().map_or(0, |players| players.len())
}

fn refusals(notices: &[Notice]) -> Vec<ActionRefusal> {
    notices
        .iter()
        .filter_map(|notice| match notice {
            Notice::Refused { refusal, .. } => Some(*refusal),
            _ => None,
        })
        .collect()
}

#[test]
fn a_host_and_two_clients_play_through_the_lobby_over_localhost_udp() {
    let mut table = Table::started();
    let seats = table.host.state().seats().to_vec();
    let names: Vec<&str> = seats.iter().map(|seat| seat.name.as_str()).collect();
    assert_eq!(names, ["Hana", "Alice", "Bob"]);

    // Hana's settlement and road come from the host, Alice's settlement from a client.
    table.play_setup_to(3);
    assert_eq!(table.host.state().log()[2].action.player, ALICE);
    table.assert_in_sync();
}

#[test]
fn a_refused_request_reaches_only_its_sender() {
    let mut table = Table::started();
    table.alice.notices.clear();
    let corner = table.host.state().game().legal_corners()[0];

    table
        .bob
        .machine
        .request_action(Action::place_settlement(HOST, corner), None);
    table.pump_until(|table| !refusals(&table.bob.notices).is_empty());
    // A message for every machine after the refusal, so Alice has seen all Bob's
    // request caused once it arrives.
    table.play_setup_to(1);

    assert_eq!(refusals(&table.bob.notices), [ActionRefusal::NotYourSeat]);
    assert!(refusals(&table.alice.notices).is_empty());
    assert!(refusals(&table.host.notices).is_empty());
    table.assert_in_sync();
}

#[test]
fn a_client_that_leaves_the_network_pauses_the_match_until_it_rejoins() {
    let mut table = Table::started();
    table.play_setup_to(2);
    table.host.notices.clear();
    table.alice.notices.clear();

    table.bob.leave_network();
    let paused = Notice::Paused { dropped: vec![BOB] };
    table.pump_until(|table| table.alice.notices.contains(&paused));
    assert_eq!(table.host.notices, [paused]);
    assert_eq!(table.host.machine.dropped(), [BOB]);

    table.bob = Machine::join(table.host.address(), "Bob");
    table.pump_until(|table| {
        table.alice.notices.contains(&Notice::Resumed) && table.bob.machine.seat().is_some()
    });
    assert!(table.host.machine.dropped().is_empty());
    assert_eq!(table.bob.machine.seat(), Some(BOB));
    table.assert_in_sync();
}

#[test]
fn a_host_that_leaves_the_network_ends_the_match_on_every_client() {
    let mut table = Table::started();
    table.host.leave_network();

    let ended = Notice::Ended {
        reason: EndReason::HostLeft,
    };
    table.pump_until(|table| {
        [&table.alice, &table.bob]
            .iter()
            .all(|client| client.notices.contains(&ended))
    });
    assert!(table.alice.machine.has_ended());
    assert!(table.bob.machine.has_ended());
}
