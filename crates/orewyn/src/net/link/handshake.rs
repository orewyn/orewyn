//! The version handshake that runs inside TLS before the first message. Each
//! side states its current version and also speaks the one before, so a
//! cluster upgrades one instance at a time. The link uses the lower of the two.
//!
//! The dialer sends `OREW`, the handshake format (1) and its version. The
//! listener answers `OREW`, the format, a status and a version.

use crate::net::link::error::LinkError;

/// The longest handshake frame.
pub(crate) const MAX_HELLO: usize = 16;

const MAGIC: &[u8; 4] = b"OREW";
const FORMAT: u8 = 1;

/// A version of the messages that the user of a link puts on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct Version(pub u16);

impl Version {
    /// The version to use when the peer's current version is `theirs`, or
    /// `None` when they are more than one apart.
    #[must_use]
    pub const fn negotiate(self, theirs: Self) -> Option<Self> {
        if self.0.abs_diff(theirs.0) > 1 {
            None
        } else if self.0 < theirs.0 {
            Some(self)
        } else {
            Some(theirs)
        }
    }
}

/// What the listener answers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Reply {
    /// The link is open and uses this version.
    Accepted(Version),
    /// The versions are too far apart; this is the listener's.
    WrongVersion(Version),
    /// The listener has no room.
    Full,
}

/// The dialer's first frame.
#[must_use]
pub fn encode_hello(current: Version) -> Vec<u8> {
    let mut out = [MAGIC.as_slice(), &[FORMAT]].concat();
    out.extend_from_slice(&current.0.to_be_bytes());
    out
}

/// Reads the dialer's first frame.
///
/// # Errors
///
/// Fails on anything but a whole hello of this format.
pub fn decode_hello(frame: &[u8]) -> Result<Version, LinkError> {
    match body(frame)? {
        [a, b] => Ok(Version(u16::from_be_bytes([*a, *b]))),
        _ => Err(LinkError::BadHandshake("wrong length")),
    }
}

/// The listener's answer.
#[must_use]
pub fn encode_reply(reply: Reply) -> Vec<u8> {
    let (status, version) = match reply {
        Reply::Accepted(v) => (0, v),
        Reply::WrongVersion(v) => (1, v),
        Reply::Full => (2, Version(0)),
    };
    let mut out = [MAGIC.as_slice(), &[FORMAT, status]].concat();
    out.extend_from_slice(&version.0.to_be_bytes());
    out
}

/// Reads the listener's answer.
///
/// # Errors
///
/// Fails on anything but a whole reply of this format.
pub fn decode_reply(frame: &[u8]) -> Result<Reply, LinkError> {
    let [status, a, b] = body(frame)? else {
        return Err(LinkError::BadHandshake("wrong length"));
    };
    let version = Version(u16::from_be_bytes([*a, *b]));
    match status {
        0 => Ok(Reply::Accepted(version)),
        1 => Ok(Reply::WrongVersion(version)),
        2 => Ok(Reply::Full),
        _ => Err(LinkError::BadHandshake("unknown status")),
    }
}

fn body(frame: &[u8]) -> Result<&[u8], LinkError> {
    match frame.strip_prefix(MAGIC.as_slice()) {
        Some([FORMAT, rest @ ..]) => Ok(rest),
        _ => Err(LinkError::BadHandshake("not an orewyn link")),
    }
}
