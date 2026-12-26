//! Where this computer is: in the network it reaches the rest by, and for the whole internet.

use std::net::{IpAddr, Ipv4Addr, Ipv6Addr, UdpSocket};

/// The address of this computer in the network it reaches the rest by. Nothing is sent: only which
/// way it would go is asked of the system.
pub(crate) fn address() -> Option<Ipv4Addr> {
    let socket = UdpSocket::bind((Ipv4Addr::UNSPECIFIED, 0)).ok()?;
    // Kept for examples: it is nobody's.
    socket.connect((Ipv4Addr::new(192, 0, 2, 1), 9)).ok()?;
    match socket.local_addr().ok()?.ip() {
        // One of the internet would open the server to all of it, with nothing encrypted.
        IpAddr::V4(at) if at.is_private() => Some(at),
        _ => None,
    }
}

/// The address of this computer that the whole internet may reach it by, when it has one.
pub(crate) fn internet_address() -> Option<Ipv6Addr> {
    let socket = UdpSocket::bind((Ipv6Addr::UNSPECIFIED, 0)).ok()?;
    // Kept for documentation: only which way it would go is asked.
    socket
        .connect((Ipv6Addr::new(0x2001, 0xdb8, 0, 0, 0, 0, 0, 1), 9))
        .ok()?;
    match socket.local_addr().ok()?.ip() {
        // Those of the whole internet start this way (RFC 4291).
        IpAddr::V6(at) if at.segments()[0] & 0xe000 == 0x2000 => Some(at),
        _ => None,
    }
}
