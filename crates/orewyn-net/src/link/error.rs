//! What can go wrong on a link.

use std::io;

use crate::net::link::handshake::Versions;

/// A link failure. Every variant ends the link or the attempt to open it,
/// except [`LinkError::BadMessageLength`], which only refuses that message.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum LinkError {
    /// The socket or TLS failed. A refused certificate shows up here.
    #[error("link I/O failed: {0}")]
    Io(#[from] io::Error),
    /// The certificate files or keys cannot be used.
    #[error("cannot use the certificate or key: {0}")]
    Certificate(String),
    /// The revocation list cannot be read, or the CA did not sign it.
    #[error("cannot use the revocation list: {0}")]
    RevocationList(String),
    /// The peer's certificate does not name an instance, or names a role
    /// that this side does not accept.
    #[error("peer refused: {0}")]
    PeerRefused(String),
    /// The two sides give no common version.
    #[error("no common link version: this side speaks {ours}, the peer {theirs}")]
    Version {
        /// The versions of this side.
        ours: Versions,
        /// The versions of the peer.
        theirs: Versions,
    },
    /// The listener has its maximum number of links.
    #[error("the peer has no room for another link")]
    Full,
    /// The handshake bytes are not this protocol.
    #[error("bad handshake: {0}")]
    BadHandshake(&'static str),
    /// A frame claims a length over the limit.
    #[error("frame of {len} bytes is over the limit of {max}")]
    FrameTooLong {
        /// Claimed length.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// A message to send is empty or over the frame limit.
    #[error("a message of {len} bytes cannot be sent (1 to {max})")]
    BadMessageLength {
        /// Length of the message.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// The handshake, a write or the peer's silence took too long.
    #[error("timed out: {0}")]
    Timeout(&'static str),
    /// The link has ended and takes no more messages.
    #[error("the link is closed")]
    Closed,
}
