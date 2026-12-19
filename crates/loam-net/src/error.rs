//! Network errors.

use std::io;

/// Why reading or writing a frame failed.
#[derive(Debug, thiserror::Error)]
#[non_exhaustive]
pub enum NetError {
    /// The socket failed.
    #[error("I/O error: {0}")]
    Io(#[from] io::Error),
    /// The peer closed the connection.
    #[error("the connection was closed")]
    Closed,
    /// A frame length prefix was not a valid VarInt.
    #[error("bad frame length prefix")]
    BadLength,
    /// A frame was longer than the limit.
    #[error("frame of {len} bytes is over the limit of {max}")]
    FrameTooLong {
        /// The length the peer sent.
        len: usize,
        /// The limit.
        max: usize,
    },
    /// A compressed packet was malformed or over the size limit.
    #[error("bad compressed packet: {0}")]
    BadCompression(&'static str),
    /// A write did not finish in time: the client reads too slowly.
    #[error("write timed out after {0:?}")]
    WriteTimeout(std::time::Duration),
}
