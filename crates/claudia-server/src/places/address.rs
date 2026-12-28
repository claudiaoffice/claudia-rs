//! The addresses devices reach each other at: the one a person tells another (this device's own), and the one they typed.

use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};

/// The port devices reach each other at, unless one says another: an address is shown without it.
pub const DEVICE_PORT: u16 = 8766;

/// Where other devices reach this one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OwnAddress {
    /// At this address, as a person tells it to another.
    At(String),
    /// Nowhere now: this computer is on no network. An address comes back by itself.
    NoNetwork,
    /// Nowhere: the settings file turns it off.
    TurnedOff,
}

impl OwnAddress {
    /// The address of the listener for devices bound to `listening`, if there is one: the address it is bound to, or, when
    /// it takes connections on every one of this computer's, the one the computer uses to reach the network.
    pub(crate) fn of(listening: Option<SocketAddr>) -> Self {
        Self::with(listening, network_ip)
    }

    fn with(listening: Option<SocketAddr>, network_ip: impl FnOnce() -> Option<IpAddr>) -> Self {
        let Some(listening) = listening else {
            return Self::TurnedOff;
        };
        let ip = if listening.ip().is_unspecified() {
            network_ip()
        } else {
            Some(listening.ip())
        };
        ip.map_or(Self::NoNetwork, |ip| {
            Self::At(DeviceAddress::of(SocketAddr::new(ip, listening.port())).shown())
        })
    }
}

/// An address of another device: a computer's name or an IP address, and a port.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeviceAddress {
    /// The name or the address, an IPv6 address without its brackets.
    host: String,
    port: u16,
}

impl DeviceAddress {
    /// The address at `address`; an IPv4 address that an IPv6 listener names in its own way is shown as people know it.
    pub(crate) fn of(address: SocketAddr) -> Self {
        Self {
            host: address.ip().to_canonical().to_string(),
            port: address.port(),
        }
    }

    /// The address `typed` by a person or kept in a file, at [`DEVICE_PORT`] when it says no port; `None` when it is none.
    #[must_use]
    pub fn typed(typed: &str) -> Option<Self> {
        let typed = typed.trim();
        let at = |host: &str, port| {
            let host = host.to_owned();
            Some(Self { host, port })
        };
        if let Ok(ip) = typed.trim_start_matches('[').trim_end_matches(']').parse::<IpAddr>() {
            return at(&ip.to_string(), DEVICE_PORT);
        }
        if let Ok(address) = typed.parse::<SocketAddr>() {
            return (address.port() != 0).then(|| Self::of(address));
        }
        let (host, port) = match typed.split_once(':') {
            Some((host, port)) => (host, port.parse().ok().filter(|&port| port != 0)?),
            None => (typed, DEVICE_PORT),
        };
        is_a_computers_name(host).then_some(())?;
        at(&host.to_lowercase(), port)
    }

    /// Whether it is on the computer at `ip`, by its number: a name is not looked up.
    pub(super) fn is_on(&self, ip: IpAddr) -> bool {
        self.host == ip.to_canonical().to_string()
    }

    /// The address as a person reads and types it: without the port when it is the usual one.
    #[must_use]
    pub fn shown(&self) -> String {
        if self.port == DEVICE_PORT {
            self.host.clone()
        } else {
            self.dialled()
        }
    }

    /// The address with its port, to be dialled.
    #[must_use]
    pub fn dialled(&self) -> String {
        if self.host.contains(':') {
            format!("[{}]:{}", self.host, self.port)
        } else {
            format!("{}:{}", self.host, self.port)
        }
    }
}

/// Whether `host` can be the name of a computer on a network: labels of letters, digits, `-` and `_`, not digits alone,
/// which is an IP address mistyped.
fn is_a_computers_name(host: &str) -> bool {
    let is_label =
        |label: &str| !label.is_empty() && label.chars().all(|c| c.is_alphanumeric() || c == '-' || c == '_');
    let labels = host.strip_suffix('.').unwrap_or(host);
    host.len() <= 253 && labels.split('.').all(is_label) && !labels.chars().all(|c| c.is_ascii_digit() || c == '.')
}

/// The address this computer uses to reach the network: the one it would send from to a computer far away, and on a network
/// that leads nowhere else, the first of its own. IPv4 only, as that is what people read out to each other. Nothing is sent.
fn network_ip() -> Option<IpAddr> {
    way_out().or_else(first_of_its_own)
}

/// The address this computer would send from to one far away; none without a way there.
fn way_out() -> Option<IpAddr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // An address kept for documentation (RFC 5737), which nobody has. Connecting a UDP socket only picks the way.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), DEVICE_PORT)).ok()?;
    first_reachable(std::iter::once(socket.local_addr().ok()?.ip()))
}

fn first_of_its_own() -> Option<IpAddr> {
    first_reachable(if_addrs::get_if_addrs().ok()?.iter().map(if_addrs::Interface::ip))
}

/// The first of `addresses` at which another computer could reach this one.
fn first_reachable(addresses: impl Iterator<Item = IpAddr>) -> Option<IpAddr> {
    let reachable =
        |ip: &IpAddr| matches!(ip, IpAddr::V4(ip) if !ip.is_unspecified() && !ip.is_loopback() && !ip.is_link_local());
    addresses.filter(reachable).min()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(address: &str) -> OwnAddress {
        OwnAddress::At(address.into())
    }

    #[test]
    fn the_own_address_leaves_the_usual_port_out() {
        let network = || Some("192.168.1.23".parse().unwrap());
        let of = |listening: &str| OwnAddress::with(Some(listening.parse().unwrap()), network);
        assert_eq!(of("0.0.0.0:8766"), at("192.168.1.23"));
        assert_eq!(of("0.0.0.0:9000"), at("192.168.1.23:9000"));
        assert_eq!(of("[::]:8766"), at("192.168.1.23"));
        assert_eq!(of("127.0.0.1:8766"), at("127.0.0.1"));
        let offline = OwnAddress::with(Some("0.0.0.0:8766".parse().unwrap()), || None);
        assert_eq!(offline, OwnAddress::NoNetwork);
        assert_eq!(OwnAddress::with(None, network), OwnAddress::TurnedOff);
    }

    #[test]
    fn an_address_is_read_as_people_type_it() {
        for (typed, dialled, shown) in [
            (" 192.168.1.23 ", "192.168.1.23:8766", "192.168.1.23"),
            ("192.168.1.23:8766", "192.168.1.23:8766", "192.168.1.23"),
            ("192.168.1.23:9000", "192.168.1.23:9000", "192.168.1.23:9000"),
            ("Bens-Laptop.local", "bens-laptop.local:8766", "bens-laptop.local"),
            ("laptop:9000", "laptop:9000", "laptop:9000"),
            ("fe80::1", "[fe80::1]:8766", "fe80::1"),
            ("[fe80::1]", "[fe80::1]:8766", "fe80::1"),
            ("[fe80::1]:9000", "[fe80::1]:9000", "[fe80::1]:9000"),
        ] {
            let address = DeviceAddress::typed(typed).unwrap();
            assert_eq!((address.dialled().as_str(), address.shown().as_str()), (dialled, shown));
            assert_eq!(DeviceAddress::typed(&address.shown()), Some(address), "{typed}");
        }
        for none in [
            "",
            " ",
            "192.168.1",
            "192.168.1.300",
            "ben's laptop",
            "a:b",
            "a:0",
            "1.2.3.4:0",
            "http://ben",
            "a..b",
        ] {
            assert_eq!(DeviceAddress::typed(none), None, "{none}");
        }
        let mapped = DeviceAddress::of("[::ffff:192.168.1.5]:9000".parse().unwrap());
        assert_eq!(mapped.shown(), "192.168.1.5:9000");
    }

    /// Whatever network the tests run on: the address is one that can be told to somebody, or there is none.
    #[test]
    fn this_computers_address_is_one_that_others_can_use() {
        let usable = |ip: IpAddr| ip.is_ipv4() && !ip.is_loopback() && !ip.is_unspecified();
        for ip in [network_ip(), way_out(), first_of_its_own()].into_iter().flatten() {
            assert!(usable(ip), "{ip}");
        }
        assert_eq!(network_ip().is_some(), way_out().or_else(first_of_its_own).is_some());
    }

    #[test]
    fn a_computer_is_reached_at_no_loopback_and_no_link_local_address() {
        let ips = [
            "0.0.0.0",
            "127.0.0.1",
            "169.254.3.4",
            "fe80::1",
            "192.168.56.11",
            "10.0.2.15",
        ];
        let first = first_reachable(ips.iter().map(|ip| ip.parse().unwrap()));
        assert_eq!(first, Some("10.0.2.15".parse().unwrap()));
        assert_eq!(first_reachable(ips[..4].iter().map(|ip| ip.parse().unwrap())), None);
    }
}
