//! The address a host tells its friends. It is worked out on this machine alone.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

/// Where friends reach a lobby bound to `bound`: a lobby on every interface is reached at
/// this machine's address in the local network.
pub fn shared_address(bound: SocketAddr) -> SocketAddr {
    if !bound.ip().is_unspecified() {
        return bound;
    }
    let ip = local_network_ip().unwrap_or(Ipv4Addr::LOCALHOST.into());
    SocketAddr::new(ip, bound.port())
}

/// This machine's address on the interface that leads out of it, or `None` without a
/// network. Connecting a UDP socket only picks its route and sends nothing, and the
/// address it names is one reserved for documentation.
fn local_network_ip() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_unspecified()).then_some(ip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_lobby_on_one_interface_is_reached_there() {
        let bound = "127.0.0.1:7878".parse().unwrap();
        assert_eq!(shared_address(bound), bound);
    }

    #[test]
    fn a_lobby_on_every_interface_names_one_and_keeps_its_port() {
        let shared = shared_address("0.0.0.0:7878".parse().unwrap());
        assert!(!shared.ip().is_unspecified());
        assert_eq!(shared.port(), 7878);
    }
}
