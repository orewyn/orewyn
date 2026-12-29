//! The version handshake that runs inside TLS before the first message. Each
//! side states the range of versions that it speaks, so a cluster upgrades one
//! instance at a time. The link uses the lower of the two current versions.
//!
//! The dialer sends `OREW`, the handshake format (2), its oldest and its
//! current version. The listener answers `OREW`, the format, a status and its
//! own two versions, from which the dialer finds the link's version.

#[cfg(test)]
mod model;

use std::fmt;

use crate::net::link::error::LinkError;

/// The longest handshake frame.
pub(crate) const MAX_HELLO: usize = 16;

const MAGIC: &[u8; 4] = b"OREW";
const FORMAT: u8 = 2;

/// A version of the messages that the user of a link puts on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u16);

/// The versions that one side of a link speaks, both ends included.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Versions {
    /// The oldest version it still speaks, never above `current`.
    pub oldest: Version,
    /// Its own version.
    pub current: Version,
}

impl Versions {
    /// A range of one version.
    #[must_use]
    pub const fn only(version: Version) -> Self {
        Self {
            oldest: version,
            current: version,
        }
    }

    /// The version of a link with a peer that speaks `theirs`: the lower of
    /// the two current ones, or `None` when a side no longer speaks it.
    #[must_use]
    pub fn negotiate(self, theirs: Self) -> Option<Version> {
        let lower = self.current.min(theirs.current);
        (lower >= self.oldest.max(theirs.oldest)).then_some(lower)
    }

    fn encode(self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.oldest.0.to_be_bytes());
        out.extend_from_slice(&self.current.0.to_be_bytes());
    }

    fn decode(bytes: &[u8]) -> Result<Self, LinkError> {
        let [a, b, c, d] = bytes else {
            return Err(LinkError::BadHandshake("wrong length"));
        };
        let oldest = Version(u16::from_be_bytes([*a, *b]));
        let current = Version(u16::from_be_bytes([*c, *d]));
        if oldest > current {
            return Err(LinkError::BadHandshake("oldest version above the current"));
        }
        Ok(Self { oldest, current })
    }
}

impl fmt::Display for Versions {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{} to {}", self.oldest.0, self.current.0)
    }
}

/// What the listener answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// The link is open; these are the listener's versions.
    Accepted(Versions),
    /// The ranges give no common version; these are the listener's.
    WrongVersion(Versions),
    /// The listener has no room.
    Full,
}

/// The dialer's first frame.
#[must_use]
pub fn encode_hello(versions: Versions) -> Vec<u8> {
    let mut out = [MAGIC.as_slice(), &[FORMAT]].concat();
    versions.encode(&mut out);
    out
}

/// Reads the dialer's first frame.
///
/// # Errors
///
/// Fails on anything but a whole hello of this format.
pub fn decode_hello(frame: &[u8]) -> Result<Versions, LinkError> {
    Versions::decode(body(frame)?)
}

/// The listener's answer.
#[must_use]
pub fn encode_reply(reply: Reply) -> Vec<u8> {
    let (status, versions) = match reply {
        Reply::Accepted(v) => (0, v),
        Reply::WrongVersion(v) => (1, v),
        Reply::Full => (2, Versions::only(Version(0))),
    };
    let mut out = [MAGIC.as_slice(), &[FORMAT, status]].concat();
    versions.encode(&mut out);
    out
}

/// Reads the listener's answer.
///
/// # Errors
///
/// Fails on anything but a whole reply of this format.
pub fn decode_reply(frame: &[u8]) -> Result<Reply, LinkError> {
    let [status, versions @ ..] = body(frame)? else {
        return Err(LinkError::BadHandshake("wrong length"));
    };
    let versions = Versions::decode(versions)?;
    match status {
        0 => Ok(Reply::Accepted(versions)),
        1 => Ok(Reply::WrongVersion(versions)),
        2 => Ok(Reply::Full),
        _ => Err(LinkError::BadHandshake("unknown status")),
    }
}

/// What a listener does with a hello: its answer, and either the version of the link with
/// the place that the link takes, or why there is no link. `place` is a free one of
/// [`Limits::max_links`](super::Limits::max_links), if there is one.
pub(crate) fn answer<P>(
    ours: Versions,
    theirs: Versions,
    place: Option<P>,
) -> (Reply, Result<(Version, P), LinkError>) {
    match (ours.negotiate(theirs), place) {
        (None, _) => (
            Reply::WrongVersion(ours),
            Err(LinkError::Version { ours, theirs }),
        ),
        (Some(_), None) => (Reply::Full, Err(LinkError::Full)),
        (Some(v), Some(place)) => (Reply::Accepted(ours), Ok((v, place))),
    }
}

/// The version of the link that a dialer with the versions `ours` has after `reply`.
///
/// # Errors
///
/// Fails when the listener refused, or when the versions give no common one.
pub(crate) fn settle(ours: Versions, reply: Reply) -> Result<Version, LinkError> {
    match reply {
        // Both sides work the version out from the same two ranges.
        Reply::Accepted(theirs) => ours
            .negotiate(theirs)
            .ok_or(LinkError::Version { ours, theirs }),
        Reply::WrongVersion(theirs) => Err(LinkError::Version { ours, theirs }),
        Reply::Full => Err(LinkError::Full),
    }
}

fn body(frame: &[u8]) -> Result<&[u8], LinkError> {
    match frame.strip_prefix(MAGIC.as_slice()) {
        Some([FORMAT, rest @ ..]) => Ok(rest),
        _ => Err(LinkError::BadHandshake("not an Orewyn link")),
    }
}
