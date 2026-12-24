//! The hosting machine: it runs the lobby, then checks, sequences and relays every action.

use crate::rules::{Action, MapChoice, PlayerColor, PlayerId};

use super::lobby::{JoinRefusal, Lobby, LobbyPlayer, Member, StartRefusal};
use super::match_state::MatchState;
use super::message::{
    ActionRefusal, ClientMessage, EndReason, HostMessage, Notice, Recording, Seat, SequencedAction,
    MESSAGE_MAX_CHARS,
};
use super::transport::{AccountId, PeerId, Transport, TransportEvent};

/// The host of a match. It holds a seat of its own and plays through
/// [`Host::request_action`] like any client.
pub struct Host<T: Transport> {
    transport: T,
    stage: Stage,
    notices: Vec<Notice>,
}

/// Where an accepted join put its client, and the client's name there.
enum Joined {
    Lobby {
        name: String,
    },
    /// Back in its dropped seat of the started match.
    Seat {
        name: String,
    },
}

enum Stage {
    Lobby(Lobby),
    Playing(Box<Playing>),
    Ended,
}

struct Playing {
    state: MatchState,
    holders: Vec<SeatHolder>,
}

/// Who holds one seat of a started match.
struct SeatHolder {
    player: PlayerId,
    /// The account the seat belongs to, if its player has one.
    account: Option<AccountId>,
    holder: Holder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Holder {
    Host,
    Peer(PeerId),
    /// The seat's client left or timed out; the match waits for it to rejoin.
    Dropped,
}

impl<T: Transport> Host<T> {
    /// Opens a lobby for a match on `map`, with the host in it as `name`.
    pub fn open(transport: T, name: String, map: MapChoice) -> Self {
        Self {
            transport,
            stage: Stage::Lobby(Lobby::new(name, map)),
            notices: Vec::new(),
        }
    }

    /// The host's transport, for a game that moves its messages once a frame.
    pub fn transport_mut(&mut self) -> &mut T {
        &mut self.transport
    }

    /// Handles everything the transport delivered, and returns what happened since the
    /// last call.
    pub fn update(&mut self) -> Vec<Notice> {
        for event in self.transport.receive() {
            self.handle(event);
        }
        std::mem::take(&mut self.notices)
    }

    /// The lobby's players while it is open.
    pub fn lobby(&self) -> Option<Vec<LobbyPlayer>> {
        match &self.stage {
            Stage::Lobby(lobby) => Some(lobby.players()),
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

    /// The host's own seat in the started match.
    pub fn seat(&self) -> Option<PlayerId> {
        match &self.stage {
            Stage::Playing(playing) => playing.seat_of(Holder::Host),
            _ => None,
        }
    }

    /// The seats that dropped and hold the match paused.
    pub fn dropped(&self) -> Vec<PlayerId> {
        match &self.stage {
            Stage::Playing(playing) => playing.dropped(),
            _ => Vec::new(),
        }
    }

    /// The map of the lobby, while it is open.
    pub fn lobby_map(&self) -> Option<MapChoice> {
        match &self.stage {
            Stage::Lobby(lobby) => Some(lobby.map),
            _ => None,
        }
    }

    /// Has the match start on `map`, which everyone in the lobby then sees.
    pub fn choose_map(&mut self, map: MapChoice) {
        if let Stage::Lobby(lobby) = &mut self.stage {
            lobby.map = map;
            self.lobby_changed();
        }
    }

    pub fn choose_color(&mut self, color: PlayerColor) {
        self.lobby_color(Member::Host, color);
    }

    /// Starts the match on the lobby's map, with its players seated in join order.
    pub fn start(&mut self) -> Result<(), StartRefusal> {
        let Stage::Lobby(lobby) = &self.stage else {
            return Err(StartRefusal::NotInLobby);
        };
        let map = lobby.map;
        let seated = lobby.seats()?;
        let seats: Vec<Seat> = seated.iter().map(|s| s.seat.clone()).collect();
        let state = MatchState::start(map, seats.clone())
            .expect("a lobby's seats have distinct colors and a valid count");
        let holders = seated
            .iter()
            .map(|s| SeatHolder {
                player: s.seat.player,
                account: s.account,
                holder: match s.member {
                    Member::Host => Holder::Host,
                    Member::Peer(peer) => Holder::Peer(peer),
                },
            })
            .collect();
        self.stage = Stage::Playing(Box::new(Playing { state, holders }));
        self.transport.send_to_all(HostMessage::Start {
            map,
            seats: seats.clone(),
        });
        self.notices.push(Notice::Started { seats });
        Ok(())
    }

    /// Requests an action for the host's own seat. The answer arrives as a notice.
    pub fn request_action(&mut self, action: Action, recording: Option<Recording>) {
        match self.sequence(Holder::Host, action, recording) {
            Ok(()) => {}
            Err(refusal) => self.notices.push(Notice::Refused { action, refusal }),
        }
    }

    /// Says `text` from the host's own seat.
    pub fn say(&mut self, text: String) {
        self.relay(Holder::Host, &text);
    }

    /// Ends the match on every client.
    pub fn quit(&mut self) {
        self.transport.send_to_all(HostMessage::HostLeft);
        self.end();
    }

    fn end(&mut self) {
        self.stage = Stage::Ended;
        self.notices.push(Notice::Ended {
            reason: EndReason::HostLeft,
        });
    }

    fn handle(&mut self, event: TransportEvent) {
        match event {
            TransportEvent::PeerDisconnected { peer } => self.drop_peer(peer),
            TransportEvent::FromPeer {
                peer,
                account,
                message,
            } => self.handle_message(peer, account, message),
            TransportEvent::HostDisconnected => self.end(),
            TransportEvent::PeerConnected { .. } | TransportEvent::FromHost { .. } => {}
        }
    }

    fn handle_message(&mut self, peer: PeerId, account: Option<AccountId>, message: ClientMessage) {
        match message {
            ClientMessage::Join { name } => self.join(peer, account, &name),
            ClientMessage::ChooseColor { color } => self.lobby_color(Member::Peer(peer), color),
            ClientMessage::Leave => self.drop_peer(peer),
            ClientMessage::Say { text } => self.relay(Holder::Peer(peer), &text),
            ClientMessage::RequestAction { action, recording } => {
                if let Err(refusal) = self.sequence(Holder::Peer(peer), action, recording) {
                    self.transport
                        .send_to_peer(peer, HostMessage::Refused { action, refusal });
                }
            }
        }
    }

    /// Passes what `sender` said on to every machine, also while the match is paused. A sender
    /// without a seat is not heard, and a message that is too long is cut.
    fn relay(&mut self, sender: Holder, text: &str) {
        let Stage::Playing(playing) = &self.stage else {
            return;
        };
        let Some(player) = playing.seat_of(sender) else {
            return;
        };
        let text: String = text.trim().chars().take(MESSAGE_MAX_CHARS).collect();
        if text.is_empty() {
            return;
        }
        self.transport.send_to_all(HostMessage::Said {
            player,
            text: text.clone(),
        });
        self.notices.push(Notice::Said { player, text });
    }

    fn join(&mut self, peer: PeerId, account: Option<AccountId>, name: &str) {
        let joined = match &mut self.stage {
            Stage::Lobby(lobby) => lobby
                .join(peer, account, name)
                .map(|name| Joined::Lobby { name }),
            Stage::Playing(playing) => playing
                .rejoin(peer, account, name)
                .map(|name| Joined::Seat { name }),
            Stage::Ended => Err(JoinRefusal::GameStarted),
        };
        match joined {
            Err(refusal) => self
                .transport
                .send_to_peer(peer, HostMessage::JoinRefused { refusal }),
            Ok(Joined::Lobby { name }) => self.joined_lobby(peer, name),
            Ok(Joined::Seat { name }) => self.rejoined(peer, name),
        }
    }

    fn joined_lobby(&mut self, peer: PeerId, name: String) {
        let Stage::Lobby(lobby) = &self.stage else {
            return;
        };
        let (players, map) = (lobby.players(), lobby.map);
        self.transport
            .send_to_peer(peer, HostMessage::Joined { name, players, map });
        self.lobby_changed();
    }

    /// Tells every machine how the lobby now stands.
    fn lobby_changed(&mut self) {
        let Stage::Lobby(lobby) = &self.stage else {
            return;
        };
        let (players, map) = (lobby.players(), lobby.map);
        self.transport.send_to_all(HostMessage::LobbyUpdate {
            players: players.clone(),
            map,
        });
        self.notices.push(Notice::Lobby { players });
    }

    fn rejoined(&mut self, peer: PeerId, name: String) {
        let Stage::Playing(playing) = &self.stage else {
            return;
        };
        let dropped = playing.dropped();
        self.transport.send_to_peer(
            peer,
            HostMessage::CatchUp {
                name,
                map: playing.state.map(),
                seats: playing.state.seats().to_vec(),
                log: playing.state.log().to_vec(),
                dropped: dropped.clone(),
            },
        );
        if dropped.is_empty() {
            self.transport.send_to_all(HostMessage::Resumed);
            self.notices.push(Notice::Resumed);
        } else {
            self.pause_changed(dropped);
        }
    }

    fn lobby_color(&mut self, member: Member, color: PlayerColor) {
        let Stage::Lobby(lobby) = &mut self.stage else {
            return;
        };
        match lobby.choose_color(member, color) {
            Ok(false) => {}
            Ok(true) => self.lobby_changed(),
            Err(color) => match member {
                Member::Peer(peer) => self
                    .transport
                    .send_to_peer(peer, HostMessage::ColorTaken { color }),
                Member::Host => self.notices.push(Notice::ColorTaken { color }),
            },
        }
    }

    /// A client left or timed out: it leaves the lobby, or its seat drops and the match
    /// pauses.
    fn drop_peer(&mut self, peer: PeerId) {
        match &mut self.stage {
            Stage::Lobby(lobby) => {
                if lobby.leave(Member::Peer(peer)) {
                    self.lobby_changed();
                }
            }
            Stage::Playing(playing) => {
                if playing.drop_peer(peer) {
                    let dropped = playing.dropped();
                    self.pause_changed(dropped);
                }
            }
            Stage::Ended => {}
        }
    }

    fn pause_changed(&mut self, dropped: Vec<PlayerId>) {
        self.transport.send_to_all(HostMessage::Paused {
            dropped: dropped.clone(),
        });
        self.notices.push(Notice::Paused { dropped });
    }

    /// Checks `action` from `sender` against the host's game, then sequences, applies and
    /// relays it to every machine.
    fn sequence(
        &mut self,
        sender: Holder,
        action: Action,
        recording: Option<Recording>,
    ) -> Result<(), ActionRefusal> {
        let Stage::Playing(playing) = &mut self.stage else {
            return Err(ActionRefusal::NotPlaying);
        };
        playing.check(sender, &action)?;
        let sequenced = SequencedAction {
            sequence: playing.state.next_sequence(),
            action,
            recording,
        };
        let events = playing
            .state
            .apply(sequenced.clone())
            .expect("a checked action applies");
        self.transport.send_to_all(HostMessage::Sequenced {
            action: sequenced.clone(),
        });
        self.notices.push(Notice::Applied {
            action: sequenced,
            events,
        });
        Ok(())
    }
}

impl Playing {
    fn seat_of(&self, holder: Holder) -> Option<PlayerId> {
        self.holders
            .iter()
            .find(|h| h.holder == holder)
            .map(|h| h.player)
    }

    fn dropped(&self) -> Vec<PlayerId> {
        self.holders
            .iter()
            .filter(|h| h.holder == Holder::Dropped)
            .map(|h| h.player)
            .collect()
    }

    fn check(&self, sender: Holder, action: &Action) -> Result<(), ActionRefusal> {
        let seat = self.seat_of(sender).ok_or(ActionRefusal::NotSeated)?;
        if !self.dropped().is_empty() {
            return Err(ActionRefusal::Paused);
        }
        if seat != action.player {
            return Err(ActionRefusal::NotYourSeat);
        }
        self.state
            .game()
            .check(action)
            .map_err(ActionRefusal::Rules)
    }

    /// Drops the seat `peer` holds. Returns whether it held one.
    fn drop_peer(&mut self, peer: PeerId) -> bool {
        let Some(seat) = self
            .holders
            .iter_mut()
            .find(|h| h.holder == Holder::Peer(peer))
        else {
            return false;
        };
        seat.holder = Holder::Dropped;
        true
    }

    /// Gives `peer` its seat back, if the seat's client dropped: the seat of `account`, or
    /// the one named `name` for a peer without an account. Returns the seat's name.
    fn rejoin(
        &mut self,
        peer: PeerId,
        account: Option<AccountId>,
        name: &str,
    ) -> Result<String, JoinRefusal> {
        let seats = self.state.seats();
        let seat = self
            .holders
            .iter_mut()
            .find(|h| match account {
                Some(_) => h.account == account,
                None => seats[h.player.index()].name == name,
            })
            .ok_or(JoinRefusal::GameStarted)?;
        if seat.holder != Holder::Dropped {
            return Err(JoinRefusal::SeatHeld);
        }
        seat.holder = Holder::Peer(peer);
        Ok(seats[seat.player.index()].name.clone())
    }
}
