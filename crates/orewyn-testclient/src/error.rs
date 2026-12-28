//! Test client errors.

use crate::net::NetError;
use crate::protocol::DecodeError;

/// Why a test client step failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum ClientError {
    /// The transport failed or the instance closed the connection.
    #[error(transparent)]
    Net(#[from] NetError),
    /// The connection could not be opened.
    #[error("connect failed: {0}")]
    Connect(#[from] std::io::Error),
    /// A packet from the instance could not be decoded.
    #[error("bad packet: {0}")]
    Decode(#[from] DecodeError),
    /// The instance did not answer in time.
    #[error("timed out waiting for {0}")]
    Timeout(&'static str),
    /// A received packet failed the codec check.
    #[error("codec check failed: {0}")]
    Codec(String),
    /// The instance sent something other than what the client expected.
    #[error("unexpected: {0}")]
    Unexpected(String),
}

/// [`ClientError::Unexpected`] with the text of `e`.
pub(crate) fn unexpected(e: impl std::fmt::Display) -> ClientError {
    ClientError::Unexpected(e.to_string())
}
