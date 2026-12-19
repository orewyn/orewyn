//! Moves frames of bytes between Loam and a Java Edition client: TCP
//! listener with connection limits, VarInt length framing, zlib compression
//! above a threshold, and AES/CFB8 encryption. No packet types live here.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing)]

mod cipher;
mod connection;
mod error;
mod frame;
mod listener;
mod varint;

pub use connection::{Connection, ConnectionConfig};
pub use error::NetError;
pub use frame::{MAX_DECOMPRESSED, MAX_FRAME};
pub use listener::{Admission, Limits, Listener, Permit};
