//! A joining machine: it follows the host's lobby, then applies the host's sequenced
//! actions to its own game in order.

use std::collections::BTreeMap;

use crate::rules::{Action, MapChoice, PlayerColor, PlayerId};

use super::lobby::LobbyPlayer;
use super::match_state::MatchState;
use super::message::{
    ClientMessage, EndReason, HostMessage, Notice, Recording, Seat, SequencedAction,
};
use super::transport::{Transport, TransportEvent};

/// A client of a match, from its join request until the match ends.
pub struct Client<T: Transport> {
    transport: T,
    /// The name asked for, then the one the host gave.
    name: String,
    stage: Stage,
    notices: Vec<Notice>,
}

enum Stage {
    /// Waiting for the host to accept the join.
    Joining,
    Lobby {
        players: Vec<LobbyPlayer>,
        map: MapChoice,
    },
    Playing(Box<Playing>),
    /// The join was refused, the client left, or the match ended.
    Ended,
}

struct Playing {
    state: MatchState,
    seat: PlayerId,
    /// Sequenced actions that arrived ahead of one still missing, by sequence number.
    ahead: BTreeMap<u32, SequencedAction>,
    dropped: Vec<PlayerId>,
}

impl<T: Transport> Client<T> {
    /// Asks the host to join as `name`, or to rejoin its dropped seat.
    pub fn join(mut transport: T, name: String) -> Self {
        transport.send_to_host(ClientMessage::Join { name: name.clone() });
        Self {
            transport,
            name,
            stage: Stage::Joining,
            notices: Vec::new(),
        }
    }

    /// The client's transport, for a game that moves its messages once a frame.
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Handles everything the transport delivered, and returns what happened since the
    /// last call.
    pub fn update(&mut self) -> Vec<Notice> {
        for event in self.transport.receive() {
            match event {
                TransportEvent::FromHost { message } => self.handle(message),
                TransportEvent::HostDisconnected => self.end(EndReason::HostLeft),
                TransportEvent::PeerConnected { .. }
                | TransportEvent::PeerDisconnected { .. }
                | TransportEvent::FromPeer { .. } => {}
            }
        }
        std::mem::take(&mut self.notices)
    }

    /// This client's name, which no one else in the lobby or match has once the host
    /// accepted the join. The host may have added a number to the name asked for.
    pub fn name(&self) -> &str {
        &self.name
    }

    pub fn lobby(&self) -> Option<&[LobbyPlayer]> {
        match &self.stage {
            Stage::Lobby { players, .. } => Some(players),
            _ => None,
        }
    }

    /// The map of the lobby, while this client is in it.
    pub fn lobby_map(&self) -> Option<MapChoice> {
        match &self.stage {
            Stage::Lobby { map, .. } => Some(*map),
            _ => None,
        }
    }

    /// The match once it has started, until it ends.
    pub fn match_state(&self) -> Option<&MatchState> {
        match &self.stage {
            Stage::Playing(playing) => Some(&playing.state),
            _ => None,
        }
    }

    /// This client's seat in the started match.
    pub fn seat(&self) -> Option<PlayerId> {
        match &self.stage {
            Stage::Playing(playing) => Some(playing.seat),
            _ => None,
        }
    }

    /// The seats that dropped and hold the match paused.
    pub fn dropped(&self) -> &[PlayerId] {
        match &self.stage {
            Stage::Playing(playing) => &playing.dropped,
            _ => &[],
        }
    }

    pub fn has_ended(&self) -> bool {
        matches!(self.stage, Stage::Ended)
    }

    pub fn choose_color(&mut self, color: PlayerColor) {
        self.transport
            .send_to_host(ClientMessage::ChooseColor { color });
    }

    /// Asks the host for `action`, with the dice tumble that decided it for a roll. The
    /// host's answer arrives as a notice.
    pub fn request_action(&mut self, action: Action, recording: Option<Recording>) {
        self.transport
            .send_to_host(ClientMessage::RequestAction { action, recording });
    }

    /// Asks the host to pass `text` on to every player of the match.
    pub fn say(&mut self, text: String) {
        self.transport.send_to_host(ClientMessage::Say { text });
    }

    /// Leaves the lobby or the match.
    pub fn leave(&mut self) {
        self.transport.send_to_host(ClientMessage::Leave);
        self.stage = Stage::Ended;
    }

    fn handle(&mut self, message: HostMessage) {
        match message {
            HostMessage::Joined { name, players, map } => self.joined(name, players, map),
            HostMessage::JoinRefused { refusal } => {
                if matches!(self.stage, Stage::Joining) {
                    self.stage = Stage::Ended;
                    self.notices.push(Notice::JoinRefused { refusal });
                }
            }
            HostMessage::LobbyUpdate { players, map } => self.lobby_update(players, map),
            HostMessage::ColorTaken { color } => self.notices.push(Notice::ColorTaken { color }),
            HostMessage::Start { map, seats } => self.start(map, seats),
            HostMessage::Sequenced { action } => self.sequenced(action),
            HostMessage::Refused { action, refusal } => {
                self.notices.push(Notice::Refused { action, refusal })
            }
            HostMessage::CatchUp {
                name,
                map,
                seats,
                log,
                dropped,
            } => self.catch_up(name, map, seats, log, dropped),
            HostMessage::Paused { dropped } => self.pause(dropped),
            HostMessage::Resumed => self.pause(Vec::new()),
            HostMessage::Said { player, text } => {
                if self.match_state().is_some() {
                    self.notices.push(Notice::Said { player, text });
                }
            }
            HostMessage::HostLeft => self.end(EndReason::HostLeft),
        }
    }

    fn joined(&mut self, name: String, players: Vec<LobbyPlayer>, map: MapChoice) {
        if matches!(self.stage, Stage::Joining) {
            self.name = name;
            self.stage = Stage::Lobby {
                players: players.clone(),
                map,
            };
            self.notices.push(Notice::Lobby { players });
        }
    }

    fn lobby_update(&mut self, update: Vec<LobbyPlayer>, drawn: MapChoice) {
        if let Stage::Lobby { players, map } = &mut self.stage {
            *players = update.clone();
            *map = drawn;
            self.notices.push(Notice::Lobby { players: update });
        }
    }

    fn start(&mut self, map: MapChoice, seats: Vec<Seat>) {
        if !matches!(self.stage, Stage::Lobby { .. }) {
            return;
        }
        self.enter_match(MatchState::start(map, seats).ok(), Vec::new());
        if let Some(state) = self.match_state() {
            let seats = state.seats().to_vec();
            self.notices.push(Notice::Started { seats });
        }
    }

    fn catch_up(
        &mut self,
        name: String,
        map: MapChoice,
        seats: Vec<Seat>,
        log: Vec<SequencedAction>,
        dropped: Vec<PlayerId>,
    ) {
        if !matches!(self.stage, Stage::Joining) {
            return;
        }
        self.name = name;
        self.enter_match(MatchState::replay(map, seats, log).ok(), dropped);
        if let Some(state) = self.match_state() {
            let seats = state.seats().to_vec();
            self.notices.push(Notice::CaughtUp { seats });
        }
    }

    /// Takes this client's seat in `state`, or ends the match if its game could not be
    /// built or it holds no seat.
    fn enter_match(&mut self, state: Option<MatchState>, dropped: Vec<PlayerId>) {
        let Some(state) = state else {
            return self.end(EndReason::OutOfSync);
        };
        let Some(seat) = state.seats().iter().find(|s| s.name == self.name) else {
            return self.end(EndReason::OutOfSync);
        };
        self.stage = Stage::Playing(Box::new(Playing {
            seat: seat.player,
            state,
            ahead: BTreeMap::new(),
            dropped,
        }));
    }

    /// Applies `action` once every action before it has been applied.
    fn sequenced(&mut self, action: SequencedAction) {
        let Stage::Playing(playing) = &mut self.stage else {
            return;
        };
        if action.sequence < playing.state.next_sequence() {
            return;
        }
        playing.ahead.insert(action.sequence, action);
        while let Some(next) = playing.ahead.remove(&playing.state.next_sequence()) {
            match playing.state.apply(next.clone()) {
                Ok(events) => self.notices.push(Notice::Applied {
                    action: next,
                    events,
                }),
                Err(_) => return self.end(EndReason::OutOfSync),
            }
        }
    }

    fn pause(&mut self, update: Vec<PlayerId>) {
        let Stage::Playing(playing) = &mut self.stage else {
            return;
        };
        playing.dropped = update.clone();
        self.notices.push(if update.is_empty() {
            Notice::Resumed
        } else {
            Notice::Paused { dropped: update }
        });
    }

    fn end(&mut self, reason: EndReason) {
        if matches!(self.stage, Stage::Ended) {
            return;
        }
        self.stage = Stage::Ended;
        self.notices.push(Notice::Ended { reason });
    }
}
