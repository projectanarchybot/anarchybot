//! Where a page may go: the public internet, and the apps of the project on this machine. Never
//! the private network, the addresses of cloud machines, or anything else of this computer.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, SocketAddr, UdpSocket};

use anarchy_tools::is_public;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Place {
    Public,
    /// This computer, where only the ports of the apps of the project are reached.
    Here,
    Forbidden,
}

pub(crate) fn place(ip: IpAddr) -> Place {
    let ip = ip.to_canonical();
    if ip.is_loopback() || ip.is_unspecified() {
        Place::Here
    } else if !is_public(ip) || is_set_aside(ip) {
        Place::Forbidden
    } else if is_own(ip) {
        Place::Here
    } else {
        Place::Public
    }
}

/// Stricter than what a document is held to: a page is also kept from the ranges set aside for
/// documentation and relays, and from every IPv6 address that may carry an IPv4 one inside.
fn is_set_aside(ip: IpAddr) -> bool {
    match ip {
        IpAddr::V4(ip) => matches!(
            ip.octets(),
            [192, 0, 2, _] | [192, 88, 99, _] | [198, 51, 100, _] | [203, 0, 113, _]
        ),
        IpAddr::V6(ip) => {
            let [first, second, ..] = ip.segments();
            // Only what is global unicast is left.
            first & 0xe000 != 0x2000
                || (first == 0x2001 && (second < 0x0200 || second == 0x0db8))
                || first == 0x2002
                || first == 0x3fff
        }
    }
}

/// Whether the address is one of this computer: it is then the one the system would leave from
/// to reach it. Nothing is sent.
fn is_own(ip: IpAddr) -> bool {
    let any: IpAddr = match ip {
        IpAddr::V4(_) => Ipv4Addr::UNSPECIFIED.into(),
        IpAddr::V6(_) => Ipv6Addr::UNSPECIFIED.into(),
    };
    UdpSocket::bind((any, 0))
        .and_then(|socket| {
            socket.connect(SocketAddr::new(ip, 9))?;
            socket.local_addr()
        })
        .is_ok_and(|from| from.ip() == ip)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_public_internet_and_this_machine_are_told_apart_from_the_rest() {
        for (address, expected) in [
            ("93.184.215.14", Place::Public),
            ("2606:4700::1111", Place::Public),
            ("127.0.0.1", Place::Here),
            ("127.8.9.1", Place::Here),
            ("::1", Place::Here),
            ("0.0.0.0", Place::Here),
            ("::ffff:127.0.0.1", Place::Here),
            ("10.0.0.1", Place::Forbidden),
            ("172.16.0.1", Place::Forbidden),
            ("192.168.1.1", Place::Forbidden),
            ("169.254.169.254", Place::Forbidden),
            ("::ffff:169.254.169.254", Place::Forbidden),
            ("100.100.100.200", Place::Forbidden),
            ("198.18.0.1", Place::Forbidden),
            ("224.0.0.251", Place::Forbidden),
            ("255.255.255.255", Place::Forbidden),
            ("fd00:ec2::254", Place::Forbidden),
            ("fe80::1", Place::Forbidden),
            ("64:ff9b::a9fe:a9fe", Place::Forbidden),
            ("2002:a9fe:a9fe::1", Place::Forbidden),
            ("2001::1", Place::Forbidden),
            ("2001:db8::1", Place::Forbidden),
        ] {
            let ip: IpAddr = address.parse().unwrap_or(IpAddr::V4(Ipv4Addr::BROADCAST));
            assert_eq!(place(ip), expected, "{address}");
        }
    }
}
