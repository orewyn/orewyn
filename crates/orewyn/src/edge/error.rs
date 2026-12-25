//! Edge errors.

use std::time::Duration;

use crate::net::NetError;
use crate::protocol::DecodeError;

/// Why a connection ended early.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum EdgeError {
    /// The transport failed or the peer closed it.
    #[error(transparent)]
    Net(#[from] NetError),
    /// A packet could not be decoded.
    #[error("bad packet: {0}")]
    Decode(#[from] DecodeError),
    /// The client did not send the next packet in time.
    #[error("timed out after {after:?} waiting for {waiting_for}")]
    Timeout {
        /// What the edge was waiting for.
        waiting_for: &'static str,
        /// How long it waited.
        after: Duration,
    },
    /// The client sent more packets than its budget allows.
    #[error("sent more than {per_second} packets a second")]
    Flood {
        /// The configured rate.
        per_second: u32,
    },
    /// The client sent a valid packet at the wrong time.
    #[error("unexpected packet {0}")]
    Unexpected(&'static str),
    /// The edge refused the client and told it why.
    #[error("refused: {0}")]
    Refused(String),
    /// The key exchange failed.
    #[error(transparent)]
    Exchange(#[from] crate::net::auth::exchange::ExchangeError),
    /// The instance's data or settings are not usable.
    #[error("setup: {0}")]
    Setup(String),
    /// The kernel let go of the player, so nothing can reach the client any more.
    #[error("the kernel dropped the player")]
    Dropped,
    /// The instance is shutting down.
    #[error("shutting down")]
    Shutdown,
}

impl EdgeError {
    /// The class of the failure, for `error.type`.
    pub(crate) const fn class(&self) -> &'static str {
        match self {
            Self::Net(NetError::Closed) => "closed",
            Self::Net(_) => "connection",
            Self::Decode(_) => "bad_packet",
            Self::Timeout { .. } => "timeout",
            Self::Flood { .. } => "flood",
            Self::Unexpected(_) => "unexpected_packet",
            Self::Refused(_) => "refused",
            Self::Exchange(_) => "key_exchange",
            Self::Setup(_) => "setup",
            Self::Dropped => "dropped",
            Self::Shutdown => "shutdown",
        }
    }

    /// Whether this is an ordinary end of a connection, not worth a warning.
    #[must_use]
    pub const fn is_quiet(&self) -> bool {
        matches!(
            self,
            Self::Net(NetError::Closed) | Self::Shutdown | Self::Refused(_)
        )
    }
}
