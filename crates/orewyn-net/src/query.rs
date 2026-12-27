//! The datagrams of the vanilla [Query protocol](https://minecraft.wiki/w/Query) (UDP, the UT3
//! format): requests in, answers out, and the challenge tokens
//! ([ADR-0254](../../../docs/adr/ADR-0254-the-query-listener.md)). No socket is here.

use std::net::SocketAddr;

use hmac::{Hmac, KeyInit as _, Mac as _};
use sha2::Sha256;

/// The first bytes of every request.
const MAGIC: [u8; 2] = [0xfe, 0xfd];
/// The type byte of a stat request and answer.
const STAT: u8 = 0;
/// The type byte of a handshake and its answer.
const HANDSHAKE: u8 = 9;
/// The length of a request for the full stat: the token and 4 bytes of padding.
const FULL_LENGTH: usize = 15;
/// The most bytes of one answer, so that it fits in one datagram.
const MAX_ANSWER: usize = 65_000;
/// The most bytes of the MOTD in an answer.
const MAX_MOTD: usize = 4_096;
/// How long one step of the token clock is.
pub const TOKEN_STEP_SECS: u64 = 5;
/// For how many steps a token is good, the one it was made in included: 25 to 30 seconds.
const TOKEN_STEPS: u64 = 6;

/// A request that may get an answer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Request {
    /// Asks for a challenge token.
    Handshake {
        /// Sent back as it came.
        session: [u8; 4],
    },
    /// Asks for the state, with the token of an earlier handshake.
    Stat {
        /// Sent back as it came.
        session: [u8; 4],
        /// The token the client was given.
        token: i32,
        /// Whether the full stat is asked for.
        full: bool,
    },
}

/// Reads one datagram. `None` for anything that gets no answer.
#[must_use]
pub fn parse(datagram: &[u8]) -> Option<Request> {
    let (magic, rest) = datagram.split_first_chunk::<2>()?;
    let (&kind, rest) = rest.split_first()?;
    let (&session, rest) = rest.split_first_chunk::<4>()?;
    if *magic != MAGIC {
        return None;
    }
    match kind {
        HANDSHAKE => Some(Request::Handshake { session }),
        STAT => Some(Request::Stat {
            session,
            token: i32::from_be_bytes(*rest.first_chunk::<4>()?),
            full: datagram.len() == FULL_LENGTH,
        }),
        _ => None,
    }
}

/// What the stats say about the instance.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Stat {
    /// The message of the day.
    pub motd: String,
    /// The version that clients run.
    pub version: String,
    /// The name of the default world.
    pub map: String,
    /// Players online.
    pub online: u32,
    /// The most players.
    pub max: u32,
    /// The game port.
    pub port: u16,
    /// The IP address the game listens on.
    pub ip: String,
}

/// A string and its closing NUL. A NUL inside would end it early, so none is written.
fn string(out: &mut Vec<u8>, s: &str) {
    out.extend(s.bytes().filter(|b| *b != 0));
    out.push(0);
}

/// `s` cut to at most `max` bytes, at a character boundary.
fn cut(s: &str, max: usize) -> &str {
    s.get(..s.floor_char_boundary(max)).unwrap_or_default()
}

fn answer(kind: u8, session: [u8; 4], body: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(body.len().saturating_add(5));
    out.push(kind);
    out.extend_from_slice(&session);
    out.extend_from_slice(body);
    out
}

/// The answer to a handshake.
#[must_use]
pub fn handshake_answer(session: [u8; 4], token: i32) -> Vec<u8> {
    let mut body = Vec::new();
    string(&mut body, &token.to_string());
    answer(HANDSHAKE, session, &body)
}

/// The answer to a stat request, around the body of [`basic_body`] or [`full_body`].
#[must_use]
pub fn stat_answer(session: [u8; 4], body: &[u8]) -> Vec<u8> {
    answer(STAT, session, body)
}

/// The body of the basic stat.
#[must_use]
pub fn basic_body(stat: &Stat) -> Vec<u8> {
    let mut out = Vec::new();
    string(&mut out, cut(&stat.motd, MAX_MOTD));
    string(&mut out, "SMP");
    string(&mut out, &stat.map);
    string(&mut out, &stat.online.to_string());
    string(&mut out, &stat.max.to_string());
    out.extend_from_slice(&stat.port.to_le_bytes());
    string(&mut out, &stat.ip);
    out
}

/// The body of the full stat, with the constant padding of vanilla. `plugins` is empty, as in
/// vanilla. Names that do not fit in one datagram are left out.
#[must_use]
pub fn full_body<S: AsRef<str>>(stat: &Stat, players: &[S]) -> Vec<u8> {
    let mut out = b"splitnum\0\x80\0".to_vec();
    let online = stat.online.to_string();
    let max = stat.max.to_string();
    let port = stat.port.to_string();
    for (key, value) in [
        ("hostname", cut(&stat.motd, MAX_MOTD)),
        ("gametype", "SMP"),
        ("game_id", "MINECRAFT"),
        ("version", &stat.version),
        ("plugins", ""),
        ("map", &stat.map),
        ("numplayers", &online),
        ("maxplayers", &max),
        ("hostport", &port),
        ("hostip", &stat.ip),
    ] {
        string(&mut out, key);
        string(&mut out, value);
    }
    out.extend_from_slice(b"\0\x01player_\0\0");
    for name in players {
        let name = name.as_ref();
        // The NUL of the name and the one that ends the list.
        if out.len().saturating_add(name.len()).saturating_add(2) > MAX_ANSWER {
            break;
        }
        string(&mut out, name);
    }
    out.push(0);
    out
}

/// Makes and checks challenge tokens without remembering them: a token is a keyed hash of the
/// address, the port and the time. No request makes the instance hold memory.
#[derive(Clone)]
pub struct Tokens(Hmac<Sha256>);

impl std::fmt::Debug for Tokens {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Tokens(<redacted>)")
    }
}

impl Tokens {
    /// Tokens of a fresh random key.
    ///
    /// # Errors
    ///
    /// Fails when the operating system gives no randomness.
    pub fn new() -> Result<Self, getrandom::Error> {
        let mut key = hmac::digest::Key::<Hmac<Sha256>>::default();
        getrandom::fill(&mut key)?;
        Ok(Self(Hmac::new(&key)))
    }

    fn at(&self, address: SocketAddr, step: u64) -> i32 {
        let mut mac = self.0.clone();
        match address.ip() {
            std::net::IpAddr::V4(ip) => mac.update(&ip.octets()),
            std::net::IpAddr::V6(ip) => mac.update(&ip.octets()),
        }
        mac.update(&address.port().to_be_bytes());
        mac.update(&step.to_be_bytes());
        let digest = mac.finalize().into_bytes();
        // Vanilla's range: 0 to 16777215.
        let [_, a, b, c, ..] = digest.0;
        i32::from_be_bytes([0, a, b, c])
    }

    /// The token of `address` at `step`, the seconds since the start over [`TOKEN_STEP_SECS`].
    #[must_use]
    pub fn issue(&self, address: SocketAddr, step: u64) -> i32 {
        self.at(address, step)
    }

    /// Whether `token` was given to `address` no more than 30 seconds before `step`.
    #[must_use]
    pub fn accepts(&self, address: SocketAddr, step: u64, token: i32) -> bool {
        (0..TOKEN_STEPS)
            .filter_map(|back| step.checked_sub(back))
            .any(|made| self.at(address, made) == token)
    }
}

#[cfg(test)]
mod tests;
