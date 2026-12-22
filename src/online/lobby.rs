//! The host's lobby: who has joined and with which colour, until the host starts.

use serde::{Deserialize, Serialize};

use crate::rules::game::{MAX_PLAYERS, MIN_PLAYERS};
use crate::rules::{PlayerColour, PlayerId};

use super::message::Seat;
use super::transport::PeerId;

/// The most players a lobby holds: a game's player limit.
pub const MAX_LOBBY_PLAYERS: usize = MAX_PLAYERS;

/// One player in the lobby, as every machine sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyPlayer {
    pub name: String,
    pub colour: PlayerColour,
}

/// Why the host refused a join.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum JoinRefusal {
    /// The name is empty.
    EmptyName,
    /// Someone in the lobby already has the name.
    NameTaken,
    /// The lobby holds the most players a game takes.
    LobbyFull,
    /// The match has started and no seat has the name.
    GameStarted,
    /// The match has started and the client in the seat with the name is still connected,
    /// or lost its connection too recently for the host to know.
    SeatHeld,
}

/// Why the host could not start the match.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StartRefusal {
    /// A game takes 3 or 4 players.
    PlayerCount { count: u32 },
    /// The match has already started or ended.
    NotInLobby,
}

/// Who a lobby player is on the host's side: the host itself, or a connected client.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Member {
    Host,
    Peer(PeerId),
}

#[derive(Debug, Clone)]
struct LobbyMember {
    member: Member,
    player: LobbyPlayer,
}

/// The lobby, in join order: the host first.
#[derive(Debug, Clone)]
pub(super) struct Lobby {
    members: Vec<LobbyMember>,
}

impl Lobby {
    pub(super) fn new(host_name: String) -> Self {
        Self {
            members: vec![LobbyMember {
                member: Member::Host,
                player: LobbyPlayer {
                    name: host_name,
                    colour: PlayerColour::ALL[0],
                },
            }],
        }
    }

    pub(super) fn players(&self) -> Vec<LobbyPlayer> {
        self.members.iter().map(|m| m.player.clone()).collect()
    }

    /// Adds `peer` as `name`, with the first colour no one has.
    pub(super) fn join(&mut self, peer: PeerId, name: String) -> Result<(), JoinRefusal> {
        self.check_join(&name)?;
        let colour = self.free_colour();
        self.members.push(LobbyMember {
            member: Member::Peer(peer),
            player: LobbyPlayer { name, colour },
        });
        Ok(())
    }

    fn check_join(&self, name: &str) -> Result<(), JoinRefusal> {
        if name.trim().is_empty() {
            return Err(JoinRefusal::EmptyName);
        }
        if self.members.len() >= MAX_LOBBY_PLAYERS {
            return Err(JoinRefusal::LobbyFull);
        }
        if self.members.iter().any(|m| m.player.name == name) {
            return Err(JoinRefusal::NameTaken);
        }
        Ok(())
    }

    fn free_colour(&self) -> PlayerColour {
        PlayerColour::ALL
            .into_iter()
            .find(|&colour| !self.colour_taken(colour))
            .expect("a full lobby still leaves a colour free")
    }

    fn colour_taken(&self, colour: PlayerColour) -> bool {
        self.members.iter().any(|m| m.player.colour == colour)
    }

    /// Gives `member` `colour`, unless another player has it. Returns whether it changed.
    pub(super) fn choose_colour(
        &mut self,
        member: Member,
        colour: PlayerColour,
    ) -> Result<bool, PlayerColour> {
        let Some(index) = self.members.iter().position(|m| m.member == member) else {
            return Ok(false);
        };
        if self.members[index].player.colour == colour {
            return Ok(false);
        }
        if self.colour_taken(colour) {
            return Err(colour);
        }
        self.members[index].player.colour = colour;
        Ok(true)
    }

    /// Removes `member`. Returns whether it was in the lobby.
    pub(super) fn leave(&mut self, member: Member) -> bool {
        let before = self.members.len();
        self.members.retain(|m| m.member != member);
        self.members.len() != before
    }

    /// The seats in join order, with who holds each, once 3 or 4 players have joined.
    pub(super) fn seats(&self) -> Result<Vec<SeatedMember>, StartRefusal> {
        let count = self.members.len();
        if !(MIN_PLAYERS..=MAX_PLAYERS).contains(&count) {
            return Err(StartRefusal::PlayerCount {
                count: count as u32,
            });
        }
        Ok(self
            .members
            .iter()
            .enumerate()
            .map(|(index, m)| SeatedMember {
                member: m.member,
                seat: Seat {
                    player: PlayerId::from_index(index),
                    name: m.player.name.clone(),
                    colour: m.player.colour,
                },
            })
            .collect())
    }
}

/// A lobby member and the seat it takes when the match starts.
#[derive(Debug, Clone)]
pub(super) struct SeatedMember {
    pub(super) member: Member,
    pub(super) seat: Seat,
}
