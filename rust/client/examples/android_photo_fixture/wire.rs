//! Bounded public-only controller protocol; never serialize attachment capabilities.

use dyapp_client::session::Submission;
use libp2p::{multiaddr::Protocol, Multiaddr};
use serde::Deserialize;
use std::io::{BufRead, Write};

pub(super) type Result<T> = std::result::Result<T, Box<dyn std::error::Error + Send + Sync>>;
const MAX_PNG: usize = 1024 * 1024;
const MAX_COMMAND: u64 = (MAX_PNG as u64) * 4 + 1024;

#[derive(Deserialize)]
#[serde(tag = "op", rename_all = "snake_case", deny_unknown_fields)]
pub(super) enum Command {
    Init {
        peer: String,
    },
    Receive {},
    Text {
        #[serde(default)]
        fixture: TextFixture,
    },
    Photo {
        bytes: Vec<u8>,
        width: u32,
        height: u32,
    },
    Quit {},
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "snake_case")]
pub(super) enum TextFixture {
    #[default]
    Plain,
    Unicode,
    MaxWord,
}

impl TextFixture {
    pub(super) fn body(self) -> String {
        match self {
            Self::Plain => "Android photo fixture".into(),
            Self::Unicode => format!(
                "left\u{202e}\u{202d}\u{202b}\u{202a}\u{202c}\u{2066}\u{2067}\u{2068}\u{2069}\
                 \u{200b}\u{2060}\u{feff}\u{00ad}\u{e0061}\u{e000}right e\u{0301} q{} \
                 \u{1f469}\u{1f3fd}\u{200d}\u{1f680} \u{0645}\u{06cc}\u{200c}\u{0631}\u{0648}\u{0645}",
                "\u{0301}".repeat(50),
            ),
            Self::MaxWord => "x".repeat(dyapp_client::chat::MAX_TEXT_BYTES),
        }
    }
}

pub(super) fn loopback(value: &str) -> Result<Multiaddr> {
    let address: Multiaddr = value.parse()?;
    let mut protocols = address.iter();
    let local = match protocols.next() {
        Some(Protocol::Ip4(ip)) => ip.is_loopback(),
        Some(Protocol::Ip6(ip)) => ip.is_loopback(),
        _ => false,
    };
    if !local
        || !matches!(protocols.next(), Some(Protocol::Tcp(1..=u16::MAX)))
        || protocols.next().is_some()
    {
        return Err("only a literal loopback IP and TCP port are permitted".into());
    }
    Ok(address)
}

pub(super) fn peer_id(value: &str) -> Result<()> {
    if value.len() != 64
        || !value
            .bytes()
            .all(|byte| byte.is_ascii_digit() || (b'a'..=b'f').contains(&byte))
    {
        return Err("expected a lowercase 64-digit owner Peer ID".into());
    }
    Ok(())
}

pub(super) fn png(bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX_PNG || !bytes.starts_with(b"\x89PNG\r\n\x1a\n") {
        return Err("fixture requires a PNG of at most 1 MiB".into());
    }
    Ok(())
}

pub(super) fn read_from(reader: impl BufRead) -> Result<Option<Command>> {
    let mut bytes = Vec::new();
    let read = reader.take(MAX_COMMAND + 1).read_until(b'\n', &mut bytes)?;
    if read == 0 {
        return Ok(None);
    }
    if u64::try_from(read)? > MAX_COMMAND || bytes.last() != Some(&b'\n') {
        return Err("controller line is oversized or unfinished".into());
    }
    Ok(Some(serde_json::from_slice(&bytes)?))
}

pub(super) fn submitted(submission: &Submission) -> serde_json::Value {
    serde_json::json!({
        "id": submission.id(),
        "accepted": matches!(submission, Submission::Accepted { .. }),
    })
}

pub(super) fn reply(value: &serde_json::Value) -> Result<()> {
    write_to(&mut std::io::stdout().lock(), value)
}

pub(super) fn write_to(output: &mut impl Write, value: &serde_json::Value) -> Result<()> {
    serde_json::to_writer(&mut *output, value)?;
    writeln!(output)?;
    output.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests;
