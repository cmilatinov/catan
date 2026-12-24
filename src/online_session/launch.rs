//! What opens an online game: the menu, its forms and a Steam friend's lobby make a
//! [`Launch`], and so do environment variables, for scripted runs: `CATAN_HOST` opens a lobby, `CATAN_JOIN` joins one,
//! `CATAN_NAME` names the player, and `CATAN_START` has the host start once that many
//! players are in.

use std::fmt;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};

use calyx_engine::net::Network;
use calyx_engine::steam::{JoinRequest, Steam};

use crate::rules::MapChoice;

use super::{OnlineSession, OpenError};

/// The port a host opens and a client joins when none is named.
pub const DEFAULT_PORT: u16 = 7878;

const HOST_VARIABLE: &str = "CATAN_HOST";
const JOIN_VARIABLE: &str = "CATAN_JOIN";
const NAME_VARIABLE: &str = "CATAN_NAME";
const START_VARIABLE: &str = "CATAN_START";

/// How a machine enters an online game.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Opening {
    Host {
        address: SocketAddr,
    },
    Join {
        address: SocketAddr,
    },
    /// Open a lobby for the player's Steam friends.
    HostSteam,
    /// Join a Steam friend's lobby.
    JoinSteam {
        request: JoinRequest,
    },
}

/// An online game to open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Launch {
    pub opening: Opening,
    pub name: String,
    /// The number of players at which the host starts the match by itself.
    pub start_at: Option<u32>,
}

/// The environment variable that does not hold what it should.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaunchError {
    variable: &'static str,
    value: String,
    expected: &'static str,
}

impl fmt::Display for LaunchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let Self {
            variable,
            value,
            expected,
        } = self;
        write!(f, "{variable} is \"{value}\" but takes {expected}.")
    }
}

impl std::error::Error for LaunchError {}

impl Launch {
    /// The game the environment asks for, or `None` when it asks for none.
    pub fn from_environment() -> Result<Option<Self>, LaunchError> {
        Self::from_variables(|variable| std::env::var(variable).ok())
    }

    fn from_variables(
        read: impl Fn(&'static str) -> Option<String>,
    ) -> Result<Option<Self>, LaunchError> {
        let read = |variable| read(variable).filter(|value| !value.trim().is_empty());
        let (opening, default_name) = match (read(HOST_VARIABLE), read(JOIN_VARIABLE)) {
            (Some(value), _) => (Opening::host(value)?, "Host"),
            (None, Some(value)) => (Opening::join(value)?, "Guest"),
            (None, None) => return Ok(None),
        };
        Ok(Some(Self {
            opening,
            name: read(NAME_VARIABLE).map_or(default_name.to_owned(), |name| name.trim().into()),
            start_at: read(START_VARIABLE).map(start_count).transpose()?,
        }))
    }

    /// Opens the session: a lobby for a match on `map`, or a join that is still on its way.
    pub fn open(
        &self,
        network: &mut Network,
        steam: &mut Steam,
        map: MapChoice,
    ) -> Result<OnlineSession, OpenError> {
        let name = self.name.clone();
        match &self.opening {
            Opening::Host { address } => OnlineSession::host(network, *address, name, map),
            Opening::Join { address } => OnlineSession::join(network, *address, name),
            Opening::HostSteam => OnlineSession::host_steam(network, steam, name, map),
            Opening::JoinSteam { request } => {
                OnlineSession::join_steam(network, steam, request.lobby, name)
            }
        }
    }
}

impl Opening {
    /// A host on every interface at the default port for `1`, at another port for a port,
    /// or on one interface for an address, such as `127.0.0.1:7878` to stay on this
    /// machine.
    fn host(value: String) -> Result<Self, LaunchError> {
        let everywhere = |port| SocketAddr::new(Ipv4Addr::UNSPECIFIED.into(), port);
        let address = match value.trim().parse::<u16>() {
            Ok(1) => Some(everywhere(DEFAULT_PORT)),
            Ok(port) => Some(everywhere(port)),
            Err(_) => parse_address(&value),
        };
        match address {
            Some(address) => Ok(Self::Host { address }),
            None => Err(LaunchError {
                variable: HOST_VARIABLE,
                value,
                expected: "1, a port or an address like 127.0.0.1:7878",
            }),
        }
    }

    fn join(value: String) -> Result<Self, LaunchError> {
        match parse_address(&value) {
            Some(address) => Ok(Self::Join { address }),
            None => Err(LaunchError {
                variable: JOIN_VARIABLE,
                value,
                expected: "the host's address, like 192.168.1.20:7878",
            }),
        }
    }
}

fn start_count(value: String) -> Result<u32, LaunchError> {
    value.trim().parse().map_err(|_| LaunchError {
        variable: START_VARIABLE,
        value,
        expected: "a number of players",
    })
}

/// The address `text` names, `ip:port` or an ip alone for the default port.
pub fn parse_address(text: &str) -> Option<SocketAddr> {
    let text = text.trim();
    let ip = || text.parse::<IpAddr>().ok();
    text.parse()
        .ok()
        .or_else(|| ip().map(|ip| SocketAddr::new(ip, DEFAULT_PORT)))
}

#[cfg(test)]
mod tests;
