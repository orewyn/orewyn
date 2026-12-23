//! Moves frames of bytes between orewyn and a Java Edition client: TCP
//! listener with connection limits, VarInt length framing, zlib compression
//! above a threshold, and AES/CFB8 encryption with a key and IV per direction. No packet
//! types live here.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing)]

pub mod auth;
mod cipher;
mod connection;
pub mod counters;
mod error;
pub mod frame;
mod listener;
pub mod query;
mod varint;
mod zlib;

pub use cipher::{StreamKey, StreamKeys};
pub use connection::{Connection, ConnectionConfig};
pub use error::NetError;
pub use frame::{MAX_DECOMPRESSED, MAX_FRAME};
pub use listener::{Admission, Limits, Listener, Permit};
