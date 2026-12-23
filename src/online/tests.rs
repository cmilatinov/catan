//! Matches played in one process over the in-memory transport. Tests drive machines
//! through their public calls and assert on each machine's notices and game state.

use crate::rules::{Action, Dice, MapChoice, MapStyle, PlayerId, Seed, SetupStep};

use super::*;

mod accounts;
mod engine_free;
mod lobby;
mod play;
mod rejoin;
mod trade_and_discard;

pub(super) const MAP: MapChoice = MapChoice {
    seed: Seed(7),
    style: MapStyle::Random,
};
pub(super) const HOST: PlayerId = PlayerId(0);
pub(super) const ALICE: PlayerId = PlayerId(1);
pub(super) const BOB: PlayerId = PlayerId(2);

/// The roll action, an 8 so no roll brings out the robber. Kept in one place so a change
/// to how a roll is built touches one line.
fn roll(player: PlayerId) -> Action {
    Action::roll(
        player,
        Dice {
            first: 3,
            second: 5,
        },
    )
}

fn recording(bytes: &[u8]) -> Recording {
    Recording {
        bytes: bytes.to_vec(),
    }
}

/// A joined client and its connection's peer id.
struct Seated {
    peer: PeerId,
    client: Client<MemoryTransport>,
    notices: Vec<Notice>,
}

fn connect(network: &MemoryNetwork, name: &str) -> Seated {
    join(network.connect(), name)
}

fn join(transport: MemoryTransport, name: &str) -> Seated {
    let peer = transport.peer().expect("a client end has a peer id");
    Seated {
        peer,
        client: Client::join(transport, name.to_string()),
        notices: Vec::new(),
    }
}

/// A host named Hana and two clients, Alice and Bob, joined in that order.
struct Table {
    network: MemoryNetwork,
    host: Host<MemoryTransport>,
    host_notices: Vec<Notice>,
    alice: Seated,
    bob: Seated,
}

impl Table {
    fn lobby() -> Self {
        let network = MemoryNetwork::new();
        let alice = connect(&network, "Alice");
        let bob = connect(&network, "Bob");
        Self::hosted(network, alice, bob)
    }

    /// The lobby Hana opens on `network`, once it has answered both clients.
    fn hosted(network: MemoryNetwork, alice: Seated, bob: Seated) -> Self {
        let host = Host::open(network.host(), "Hana".to_string(), MAP);
        let mut table = Self {
            network,
            host,
            host_notices: Vec::new(),
            alice,
            bob,
        };
        table.settle();
        table
    }

    fn started() -> Self {
        let mut table = Self::lobby();
        table.host.start().expect("three players can start");
        table.settle();
        table.take_notices();
        table
    }

    /// Updates every machine until no machine has anything left to handle.
    fn settle(&mut self) {
        loop {
            let host = self.host.update();
            let alice = self.alice.client.update();
            let bob = self.bob.client.update();
            let quiet = host.is_empty() && alice.is_empty() && bob.is_empty();
            self.host_notices.extend(host);
            self.alice.notices.extend(alice);
            self.bob.notices.extend(bob);
            if quiet {
                return;
            }
        }
    }

    fn take_notices(&mut self) -> TableNotices {
        TableNotices {
            host: std::mem::take(&mut self.host_notices),
            alice: std::mem::take(&mut self.alice.notices),
            bob: std::mem::take(&mut self.bob.notices),
        }
    }

    /// Requests `action` from the machine whose seat it names.
    fn request(&mut self, action: Action, recording: Option<Recording>) {
        match action.player {
            HOST => self.host.request_action(action, recording),
            ALICE => self.alice.client.request_action(action, recording),
            BOB => self.bob.client.request_action(action, recording),
            other => panic!("no machine holds seat {other:?}"),
        }
    }

    fn host_state(&self) -> &MatchState {
        self.host.match_state().expect("the host's match started")
    }

    /// Plays setup through with the first legal pick each time.
    fn play_setup(&mut self) {
        while let Some(step) = self.host_state().game().phase().setup_step() {
            self.request(setup_action(self.host_state(), step), None);
            self.settle();
        }
    }

    /// Asserts every machine holds the same match: seed, seats, log and game state.
    fn assert_in_sync(&self) {
        let host = self.host_state();
        for seated in [&self.alice, &self.bob] {
            let state = seated
                .client
                .match_state()
                .expect("the client's match started");
            assert_eq!(state.game(), host.game(), "{}'s game", seated.client.name());
            assert_eq!(state, host, "{}'s match", seated.client.name());
        }
    }
}

/// The active player's next setup placement, with the first legal pick.
pub(super) fn setup_action(state: &MatchState, step: SetupStep) -> Action {
    let game = state.game();
    let player = game.active_player();
    match step {
        SetupStep::Settlement => Action::place_settlement(player, game.legal_corners()[0]),
        SetupStep::Road { .. } => Action::place_road(player, game.legal_edges()[0]),
    }
}

/// The notices each machine of a [`Table`] produced.
struct TableNotices {
    host: Vec<Notice>,
    alice: Vec<Notice>,
    bob: Vec<Notice>,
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

fn applied(notices: &[Notice]) -> Vec<SequencedAction> {
    notices
        .iter()
        .filter_map(|notice| match notice {
            Notice::Applied { action, .. } => Some(action.clone()),
            _ => None,
        })
        .collect()
}
