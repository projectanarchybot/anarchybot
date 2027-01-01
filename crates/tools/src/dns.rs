//! The two kinds of record of the DNS that the system does not look up for a program: where a
//! service of a domain is (SRV) and who keeps its mail (MX). Asked of the resolver the system
//! names; where it names none in `/etc/resolv.conf`, as on Windows, there is no answer.

use std::{net::IpAddr, time::Duration};

use ring::rand::{SecureRandom, SystemRandom};
use tokio::{net::UdpSocket, time::timeout};

const PATIENCE: Duration = Duration::from_secs(3);
const MX: u16 = 15;
const SRV: u16 = 33;
/// An answer over UDP is no longer.
const LARGEST: usize = 4096;

/// The host and port of each place a service is at, the preferred first.
pub(crate) async fn services(name: &str) -> Vec<(String, u16)> {
    let Some((message, records)) = asked(name, SRV).await else {
        return Vec::new();
    };
    let mut found: Vec<_> = records
        .into_iter()
        .filter_map(|at| {
            let priority = number(&message, at)?;
            let port = number(&message, at + 4)?;
            let (host, _) = name_at(&message, at + 6)?;
            // The root as the target says there is no such service.
            (!host.is_empty()).then_some((priority, host, port))
        })
        .collect();
    found.sort_by_key(|(priority, ..)| *priority);
    found
        .into_iter()
        .map(|(_, host, port)| (host, port))
        .collect()
}

/// The preferred of those that take the mail of a domain.
pub(crate) async fn mail_keeper(domain: &str) -> Option<String> {
    let (message, records) = asked(domain, MX).await?;
    let found = records.into_iter().filter_map(|at| {
        let preference = number(&message, at)?;
        Some((preference, name_at(&message, at + 2)?.0))
    });
    found
        .min_by_key(|(preference, _)| *preference)
        .map(|(_, host)| host)
}

/// The answer of the resolver, and where the data of each record of `kind` begins in it.
async fn asked(name: &str, kind: u16) -> Option<(Vec<u8>, Vec<usize>)> {
    let resolvers = tokio::fs::read_to_string("/etc/resolv.conf").await.ok()?;
    let resolver: IpAddr = resolvers.lines().find_map(|line| {
        let address = line.strip_prefix("nameserver")?.trim();
        address.parse().ok()
    })?;
    // Unpredictable, so that an answer is not easily forged.
    let mut id = [0; 2];
    SystemRandom::new().fill(&mut id).ok()?;
    let query = question(id, name, kind)?;
    let here = if resolver.is_ipv4() {
        "0.0.0.0:0"
    } else {
        "[::]:0"
    };
    let socket = UdpSocket::bind(here).await.ok()?;
    socket.connect((resolver, 53)).await.ok()?;
    socket.send(&query).await.ok()?;
    let mut message = vec![0; LARGEST];
    let read = timeout(PATIENCE, socket.recv(&mut message)).await.ok()?;
    message.truncate(read.ok()?);
    let records = records(&message, id, kind)?;
    Some((message, records))
}

fn question(id: [u8; 2], name: &str, kind: u16) -> Option<Vec<u8>> {
    // Recursion desired, one question.
    let mut query = vec![id[0], id[1], 1, 0, 0, 1, 0, 0, 0, 0, 0, 0];
    for label in name.split('.') {
        let length = u8::try_from(label.len()).ok().filter(|&length| length < 64);
        query.push(length.filter(|&length| length > 0)?);
        query.extend_from_slice(label.as_bytes());
    }
    query.push(0);
    query.extend_from_slice(&kind.to_be_bytes());
    // Of the internet.
    query.extend_from_slice(&[0, 1]);
    Some(query)
}

fn number(message: &[u8], at: usize) -> Option<u16> {
    let bytes = message.get(at..at + 2)?;
    Some(u16::from_be_bytes([bytes[0], bytes[1]]))
}

/// The name written at `at`, following its pointers, and where what comes after it begins.
fn name_at(message: &[u8], mut at: usize) -> Option<(String, usize)> {
    let mut labels = Vec::new();
    let mut after = None;
    // A name of pointers that go in circles ends here.
    for _ in 0..128 {
        let length = usize::from(*message.get(at)?);
        if length == 0 {
            return Some((labels.join("."), after.unwrap_or(at + 1)));
        }
        if length >= 192 {
            after.get_or_insert(at + 2);
            at = usize::from(number(message, at)? & 0x3fff);
        } else {
            let label = message.get(at + 1..at + 1 + length)?;
            // Nothing that would mean something else inside an address.
            let of_a_name = |byte: &u8| byte.is_ascii_alphanumeric() || b"-_".contains(byte);
            if !label.iter().all(of_a_name) {
                return None;
            }
            labels.push(std::str::from_utf8(label).ok()?);
            at += 1 + length;
        }
    }
    None
}

fn records(message: &[u8], id: [u8; 2], kind: u16) -> Option<Vec<usize>> {
    let answers = message.get(..2) == Some(&id[..]) && message.get(2)? & 0x80 != 0;
    if !answers {
        return None;
    }
    let mut at = 12;
    for _ in 0..number(message, 4)? {
        at = name_at(message, at)?.1 + 4;
    }
    let mut found = Vec::new();
    for _ in 0..number(message, 6)? {
        at = name_at(message, at)?.1;
        let of = number(message, at)?;
        let length = usize::from(number(message, at + 8)?);
        if of == kind {
            found.push(at + 10);
        }
        at += 10 + length;
    }
    Some(found)
}

#[cfg(test)]
mod tests {
    use anyhow::{Context, Result, ensure};

    use super::*;

    #[test]
    fn an_answer_is_read_with_its_pointers() -> Result<()> {
        let mut message = question([7, 9], "_imaps._tcp.exemplo.com", SRV).context("question")?;
        message[2] = 0x81;
        message[7] = 1;
        // One record: the name asked, by a pointer, then "imap" inside `exemplo.com`.
        message.extend_from_slice(&[0xc0, 12, 0, 33, 0, 1, 0, 0, 0, 60, 0, 13]);
        let data = message.len();
        message.extend_from_slice(&[0, 5, 0, 0, 3, 225, 4]);
        message.extend_from_slice(b"imap");
        message.extend_from_slice(&[0xc0, 24]);

        ensure!(records(&message, [7, 9], SRV) == Some(vec![data]));
        ensure!(records(&message, [7, 8], SRV).is_none());
        let (name, _) = name_at(&message, data + 6).context("target")?;
        ensure!(name == "imap.exemplo.com", "{name}");
        ensure!(number(&message, data + 4) == Some(993));
        ensure!(name_at(b"\x03a/b\0", 0).is_none());
        // Pointers in a circle end instead of going on.
        ensure!(name_at(&[0xc0, 0], 0).is_none());
        Ok(())
    }
}
