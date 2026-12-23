//! The host's lobby: who has joined and with which color, until the host starts.

use serde::{Deserialize, Serialize};

use crate::rules::game::{MAX_PLAYERS, MIN_PLAYERS};
use crate::rules::{MapChoice, PlayerColor, PlayerId};

use super::message::Seat;
use super::transport::{AccountId, PeerId};

/// The most players a lobby holds: a game's player limit.
pub const MAX_LOBBY_PLAYERS: usize = MAX_PLAYERS;

/// The longest name a player can type. Every screen shows it whole.
pub const NAME_MAX_CHARS: usize = 50;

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
    /// Someone in the lobby already has the name, and the client has no account.
    NameTaken,
    /// The lobby holds the most players a game takes.
    LobbyFull,
    /// The match has started and no seat is the client's.
    GameStarted,
    /// The client in the player's seat, or in the lobby with the same account, is still
    /// connected, or lost its connection too recently for the host to know.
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
    account: Option<AccountId>,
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
                account: None,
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

    /// Adds `peer` as `name`, with the first color no one has. A taken name gets a number
    /// if the peer has an account. Returns the name it joined with.
    pub(super) fn join(
        &mut self,
        peer: PeerId,
        account: Option<AccountId>,
        name: &str,
    ) -> Result<String, JoinRefusal> {
        self.check_join(account, name)?;
        let name = self.free_name(name);
        let color = self.free_color();
        self.members.push(LobbyMember {
            member: Member::Peer(peer),
            account,
            player: LobbyPlayer {
                name: name.clone(),
                color,
            },
        });
        Ok(name)
    }

    fn check_join(&self, account: Option<AccountId>, name: &str) -> Result<(), JoinRefusal> {
        if name.trim().is_empty() {
            return Err(JoinRefusal::EmptyName);
        }
        // Checked before the rest, so a player whose own lost connection still fills the
        // lobby is told to try again.
        if account.is_some() && self.members.iter().any(|m| m.account == account) {
            return Err(JoinRefusal::SeatHeld);
        }
        if self.members.len() >= MAX_LOBBY_PLAYERS {
            return Err(JoinRefusal::LobbyFull);
        }
        if account.is_none() && self.name_taken(name) {
            return Err(JoinRefusal::NameTaken);
        }
        Ok(())
    }

    fn name_taken(&self, name: &str) -> bool {
        self.members.iter().any(|m| m.player.name == name)
    }

    /// `name`, or if it is taken, `name` with the first free number from 2 added, cut to
    /// fit [`NAME_MAX_CHARS`].
    fn free_name(&self, name: &str) -> String {
        if !self.name_taken(name) {
            return name.to_owned();
        }
        (2..)
            .map(|number| {
                let number = format!(" {number}");
                let kept = name.chars().take(NAME_MAX_CHARS - number.len());
                kept.collect::<String>() + &number
            })
            .find(|name| !self.name_taken(name))
            .expect("a lobby has fewer players than there are numbers")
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
                account: m.account,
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
    pub(super) account: Option<AccountId>,
    pub(super) seat: Seat,
}
