//! The host's lobby: who has joined and with which color, until the host starts.

use serde::{Deserialize, Serialize};

use crate::rules::game::{MAX_PLAYERS, MIN_PLAYERS};
use crate::rules::{MapChoice, PlayerColor, PlayerId};

use super::message::Seat;
use super::transport::PeerId;

/// The most players a lobby holds: a game's player limit.
pub const MAX_LOBBY_PLAYERS: usize = MAX_PLAYERS;

/// One player in the lobby, as every machine sees it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LobbyPlayer {
    pub name: String,
    pub color: PlayerColor,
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
    /// A game takes 2 to 4 players.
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
    /// The map the match will be on.
    pub(super) map: MapChoice,
}

impl Lobby {
    pub(super) fn new(host_name: String, map: MapChoice) -> Self {
        Self {
            members: vec![LobbyMember {
                member: Member::Host,
                player: LobbyPlayer {
                    name: host_name,
                    color: PlayerColor::ALL[0],
                },
            }],
            map,
        }
    }

    pub(super) fn players(&self) -> Vec<LobbyPlayer> {
        self.members.iter().map(|m| m.player.clone()).collect()
    }

    /// Adds `peer` as `name`, with the first color no one has.
    pub(super) fn join(&mut self, peer: PeerId, name: String) -> Result<(), JoinRefusal> {
        self.check_join(&name)?;
        let color = self.free_color();
        self.members.push(LobbyMember {
            member: Member::Peer(peer),
            player: LobbyPlayer { name, color },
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

    fn free_color(&self) -> PlayerColor {
        PlayerColor::ALL
            .into_iter()
            .find(|&color| !self.color_taken(color))
            .expect("a full lobby still leaves a color free")
    }

    fn color_taken(&self, color: PlayerColor) -> bool {
        self.members.iter().any(|m| m.player.color == color)
    }

    /// Gives `member` `color`, unless another player has it. Returns whether it changed.
    pub(super) fn choose_color(
        &mut self,
        member: Member,
        color: PlayerColor,
    ) -> Result<bool, PlayerColor> {
        let Some(index) = self.members.iter().position(|m| m.member == member) else {
            return Ok(false);
        };
        if self.members[index].player.color == color {
            return Ok(false);
        }
        if self.color_taken(color) {
            return Err(color);
        }
        self.members[index].player.color = color;
        Ok(true)
    }

    /// Removes `member`. Returns whether it was in the lobby.
    pub(super) fn leave(&mut self, member: Member) -> bool {
        let before = self.members.len();
        self.members.retain(|m| m.member != member);
        self.members.len() != before
    }

    /// The seats in join order, with who holds each, once 2 to 4 players have joined.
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
                    color: m.player.color,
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
