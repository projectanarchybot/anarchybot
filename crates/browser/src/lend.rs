//! What a computer opens for another of its account that goes out by its internet. It is decided
//! here, by the computer that lends: it resolves the name itself and trusts nothing it is told.

use std::{
    io,
    net::{IpAddr, SocketAddr},
};

use anarchy_line::WAY_PORTS;
use tokio::{
    net::{TcpStream, lookup_host},
    time::timeout,
};

use crate::{
    address::{Place, place},
    wall::{CONNECT_WITHIN, RESOLVE_WITHIN},
};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NotLent {
    /// This computer opens no such place.
    Forbidden,
    /// The place did not answer.
    Unreachable,
}

/// What this computer never opens beyond what no page reaches.
#[derive(Debug, Clone, Default)]
pub struct OffLimits {
    /// The names it is known by.
    pub names: Vec<String>,
    /// Addresses of it or of its house that look public: of IPv6, its whole network.
    pub addresses: Vec<IpAddr>,
}

/// A connection to `host` and `port`, to the very addresses that were checked.
///
/// # Errors
///
/// Fails when the place is not one to be opened, or does not answer.
pub async fn lend(host: &str, port: u16, own: &OffLimits) -> Result<TcpStream, NotLent> {
    let bare = host.trim_start_matches('[').trim_end_matches(']');
    let name = bare.trim_end_matches('.').to_ascii_lowercase();
    if !WAY_PORTS.contains(&port) || own.names.iter().any(|one| one.eq_ignore_ascii_case(&name)) {
        return Err(NotLent::Forbidden);
    }
    let Ok(Ok(found)) = timeout(RESOLVE_WITHIN, lookup_host((bare, port))).await else {
        return Err(NotLent::Unreachable);
    };
    let checked = checked(found.collect(), own)?;
    for address in checked {
        if let Ok(Ok(stream)) = timeout(CONNECT_WITHIN, TcpStream::connect(address)).await {
            without_delay(&stream).map_err(|_| NotLent::Unreachable)?;
            return Ok(stream);
        }
    }
    Err(NotLent::Unreachable)
}

fn without_delay(stream: &TcpStream) -> io::Result<()> {
    stream.set_nodelay(true)
}

/// All of `found`, when each is of the public internet and none is of this computer's house. One
/// bad address among good ones is a name not to be trusted.
fn checked(found: Vec<SocketAddr>, own: &OffLimits) -> Result<Vec<SocketAddr>, NotLent> {
    let forbidden = found.iter().any(|at| {
        let ip = at.ip().to_canonical();
        place(ip) != Place::Public || own.addresses.iter().any(|one| of_one_house(ip, *one))
    });
    match found.is_empty() {
        true => Err(NotLent::Unreachable),
        false if forbidden => Err(NotLent::Forbidden),
        false => Ok(found),
    }
}

/// The same address, or of IPv6 the same network of 64 bits, in which each device of a house has
/// an address of its own that looks like any other of the internet.
fn of_one_house(ip: IpAddr, own: IpAddr) -> bool {
    match (ip, own.to_canonical()) {
        (IpAddr::V6(ip), IpAddr::V6(own)) => ip.segments()[..4] == own.segments()[..4],
        (ip, own) => ip == own,
    }
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::{NotLent, OffLimits, checked, lend};

    fn own() -> Result<OffLimits> {
        Ok(OffLimits {
            names: vec!["casa.example.org".to_owned()],
            addresses: vec![
                "2804:14d:1:2::10".parse().context("v6")?,
                "93.184.215.14".parse().context("v4")?,
            ],
        })
    }

    fn found(addresses: &[&str]) -> Result<Vec<std::net::SocketAddr>> {
        let parsed = addresses
            .iter()
            .map(|one| one.parse().map(|ip| std::net::SocketAddr::new(ip, 443)));
        Ok(parsed.collect::<Result<_, _>>()?)
    }

    /// Catches the house's own network, cloud machines, its public address and its IPv6 network
    /// being opened, and a name with one bad address among good ones.
    #[test]
    fn a_name_that_resolves_inside_is_opened_nowhere() -> Result<()> {
        let own = own()?;
        for inside in [
            &["192.168.0.1"][..],
            &["10.1.2.3"],
            &["100.64.0.1"],
            &["127.0.0.1"],
            &["::1"],
            &["169.254.169.254"],
            &["::ffff:169.254.169.254"],
            &["fe80::1"],
            &["fd00::1"],
            &["1.1.1.1", "192.168.0.1"],
            &["93.184.215.14"],
            &["2804:14d:1:2:aaaa::1"],
        ] {
            let told = checked(found(inside)?, &own);
            ensure!(told == Err(NotLent::Forbidden), "{inside:?}");
        }
        let public = found(&["1.1.1.1", "2804:14d:1:3::1"])?;
        ensure!(checked(public.clone(), &own) == Ok(public));
        Ok(())
    }

    /// Catches ports other than those of the web, e-mail among them, its own names, and addresses
    /// written as they are.
    #[tokio::test]
    async fn only_the_ports_of_the_web_are_opened_and_never_its_own_name() -> Result<()> {
        let own = own()?;
        for (host, port) in [
            ("1.1.1.1", 22),
            ("1.1.1.1", 25),
            ("1.1.1.1", 587),
            ("1.1.1.1", 993),
            ("1.1.1.1", 8080),
            ("CASA.example.org.", 443),
            ("192.168.1.1", 80),
            ("[::1]", 443),
            ("localhost", 443),
        ] {
            let told = lend(host, port, &own).await;
            ensure!(matches!(told, Err(NotLent::Forbidden)), "{host}:{port}");
        }
        Ok(())
    }
}
