//! How far an address is from this machine, and what a name may stand for. An address that came
//! from a document of somebody else is held to these, so that it cannot reach inside.

use std::{
    future::Future,
    io,
    net::{IpAddr, SocketAddr},
    pin::Pin,
    task::{Context, Poll},
    time::Duration,
};

use hyper_util::client::legacy::connect::dns::Name;
use tokio::{
    net::{TcpStream, lookup_host},
    time::timeout,
};
use tower_service::Service;

const CONNECT: Duration = Duration::from_secs(10);

/// From the nearest to the farthest.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Reach {
    Machine,
    Network,
    World,
}

/// The reach of a host as written: an address, or a name judged without asking what it stands for.
pub(crate) fn reach(host: &str) -> Reach {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    if let Ok(ip) = bare.parse::<IpAddr>() {
        return match ip.to_canonical() {
            ip if ip.is_loopback() => Reach::Machine,
            IpAddr::V4(ip) if ip.is_private() => Reach::Network,
            IpAddr::V6(ip) if ip.is_unique_local() || ip.is_unicast_link_local() => Reach::Network,
            _ => Reach::World,
        };
    }
    let name = host.to_ascii_lowercase();
    if name == "localhost" {
        Reach::Machine
    } else if name.ends_with(".local") || (!name.contains('.') && !is_number(&name)) {
        Reach::Network
    } else {
        Reach::World
    }
}

/// Whether the system would read the name as an IPv4 address written as one number, which may be
/// anywhere.
pub(crate) fn is_number(name: &str) -> bool {
    let (digits, radix) = match name.strip_prefix("0x") {
        Some(digits) => (digits, 16),
        None => (name, 10),
    };
    digits.chars().all(|digit| digit.is_digit(radix))
}

/// The addresses the clouds answer at about the machine that asks: all link-local ones, and the
/// few that are not.
pub(crate) fn is_metadata_ip(ip: IpAddr) -> bool {
    match ip.to_canonical() {
        IpAddr::V4(ip) => ip.is_link_local() || ip.octets() == [100, 100, 100, 200],
        IpAddr::V6(ip) => ip.segments()[..2] == [0xfd00, 0x0ec2],
    }
}

/// Where no address of a document may lead, whoever wrote it: what cloud machines keep their keys
/// behind, and what is not one machine.
fn is_never(ip: IpAddr) -> bool {
    is_metadata_ip(ip)
        || match ip.to_canonical() {
            IpAddr::V4(ip) => ip.is_unspecified() || ip.is_multicast() || ip.is_broadcast(),
            IpAddr::V6(ip) => {
                ip.is_unicast_link_local() || ip.is_unspecified() || ip.is_multicast()
            }
        }
}

/// Whether an address is one of the web at large.
#[must_use]
pub fn is_public(ip: IpAddr) -> bool {
    if is_never(ip) {
        return false;
    }
    match ip.to_canonical() {
        IpAddr::V4(ip) => {
            let [first, second, third, _] = ip.octets();
            !(ip.is_loopback()
                || ip.is_private()
                || first == 0
                || first >= 240
                // Shared by carriers, kept by protocols and set apart for measuring.
                || (first == 100 && (64..128).contains(&second))
                || (first == 192 && second == 0 && third == 0)
                || (first == 198 && (second == 18 || second == 19)))
        }
        IpAddr::V6(ip) => {
            // The last one carries an IPv4 address, which may be a private one.
            !(ip.is_loopback() || ip.is_unique_local() || ip.segments()[..2] == [0x0064, 0xff9b])
        }
    }
}

/// Whether a name, or the address itself as written, may stand for this one in a document of
/// somebody else.
pub(crate) fn may_resolve_to(name: &str, ip: IpAddr) -> bool {
    match reach(name) {
        Reach::World => is_public(ip),
        Reach::Machine | Reach::Network => !is_never(ip),
    }
}

/// Whether an address a person typed may be fetched. A server reached from the web goes to the
/// web alone; one at home also reaches what is beside it. Neither goes where a cloud keeps keys.
/// A name is judged by what is written, and again by what it stands for when it is connected to.
pub(crate) fn may_fetch(host: &str, public_only: bool) -> bool {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    match bare.parse::<IpAddr>() {
        Ok(ip) if public_only => is_public(ip),
        Ok(ip) => !is_never(ip),
        Err(_) => !public_only || reach(host) == Reach::World,
    }
}

/// Finds the addresses of a name, and refuses them when guarding and one of them may not be it.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Resolver {
    Any,
    Guarded,
    /// Nothing but the web, whatever the name says.
    Public,
}

impl Resolver {
    /// Whether a name may stand for this address.
    pub(crate) fn may(self, name: &str, ip: IpAddr) -> bool {
        match self {
            Self::Any => true,
            Self::Guarded => may_resolve_to(name, ip),
            Self::Public => is_public(ip),
        }
    }
}

/// Why a connection could not be opened.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Undialed {
    /// The wall does not let anything go there.
    Forbidden,
    Unreachable,
}

/// Opens a connection to what a person or a service named, held to the wall: with `public_only`,
/// for a server reached from the web, nothing but the web is reached.
pub(crate) async fn dial(
    host: &str,
    port: u16,
    public_only: bool,
) -> Result<(TcpStream, SocketAddr), Undialed> {
    if !may_fetch(host, public_only) {
        return Err(Undialed::Forbidden);
    }
    let wall = if public_only {
        Resolver::Public
    } else {
        Resolver::Guarded
    };
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let found = timeout(CONNECT, lookup_host((bare, port))).await;
    let found: Vec<_> = found
        .map_err(|_| Undialed::Unreachable)?
        .map_err(|_| Undialed::Unreachable)?
        .collect();
    // One that may not is enough: which of them is used is not ours to choose.
    if !found.iter().all(|one| wall.may(host, one.ip())) {
        return Err(Undialed::Forbidden);
    }
    let connected = async {
        for address in found {
            if let Ok(stream) = TcpStream::connect(address).await {
                return Some((stream, address));
            }
        }
        None
    };
    let (stream, address) = timeout(CONNECT, connected)
        .await
        .ok()
        .flatten()
        .ok_or(Undialed::Unreachable)?;
    // Short messages that wait for their answer.
    let _ = stream.set_nodelay(true);
    Ok((stream, address))
}

type Found = Pin<Box<dyn Future<Output = io::Result<std::vec::IntoIter<SocketAddr>>> + Send>>;

impl Service<Name> for Resolver {
    type Response = std::vec::IntoIter<SocketAddr>;
    type Error = io::Error;
    type Future = Found;

    fn poll_ready(&mut self, _: &mut Context<'_>) -> Poll<io::Result<()>> {
        Poll::Ready(Ok(()))
    }

    fn call(&mut self, name: Name) -> Found {
        let resolver = *self;
        Box::pin(async move {
            let found: Vec<_> = lookup_host((name.as_str(), 0)).await?.collect();
            let may = |ip| resolver.may(name.as_str(), ip);
            // One that may not is enough: which of them is used is not ours to choose.
            if !found.iter().all(|one| may(one.ip())) {
                return Err(io::ErrorKind::PermissionDenied.into());
            }
            Ok(found.into_iter())
        })
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context as _, Result};

    use super::*;

    #[test]
    fn a_public_name_never_stands_for_an_address_inside() -> Result<()> {
        for (name, ip, may) in [
            ("auth.example.com", "203.0.113.9", true),
            ("auth.example.com", "2001:db8::9", true),
            ("auth.example.com", "127.0.0.1", false),
            ("auth.example.com", "10.0.0.5", false),
            ("auth.example.com", "192.168.1.1", false),
            ("auth.example.com", "100.64.0.1", false),
            ("auth.example.com", "169.254.169.254", false),
            ("auth.example.com", "::1", false),
            ("auth.example.com", "::ffff:10.0.0.1", false),
            ("auth.example.com", "64:ff9b::a00:1", false),
            ("auth.example.com", "fd12::1", false),
            ("2130706433", "127.0.0.1", false),
            ("localhost", "127.0.0.1", true),
            ("nas.local", "192.168.1.1", true),
            ("metadata", "169.254.169.254", false),
            ("cloud", "100.100.100.200", false),
            ("cloud", "fd00:ec2::254", false),
        ] {
            let ip: IpAddr = ip.parse().context("an address")?;
            assert_eq!(may_resolve_to(name, ip), may, "{name} {ip}");
        }
        Ok(())
    }
}
