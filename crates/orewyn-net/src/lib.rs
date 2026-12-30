//! Moves frames of bytes between Orewyn and a Java Edition client: TCP
//! listener with connection limits, VarInt length framing, zlib compression
//! above a threshold, and AES/CFB8 encryption with a key and IV per direction. It also
//! reads the JSON-RPC messages of the management protocol. No packet types live here.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing, clippy::string_slice)]

pub mod address;
pub mod auth;
pub mod cipher;
mod connection;
pub mod counters;
mod error;
pub mod frame;
pub mod jsonrpc;
#[cfg(feature = "instance")]
pub mod link;
mod listener;
pub mod places;
pub mod proxy_protocol;
pub mod query;
mod varint;
mod zlib;

use orewyn_model::secret;
use orewyn_telemetry as telemetry;
// The files keep the paths they had as a module of `orewyn` (ADR-0693).
use crate as net;

pub use cipher::{StreamKey, StreamKeys};
pub use connection::{Connection, ConnectionConfig};
pub use error::NetError;
pub use frame::{MAX_DECOMPRESSED, MAX_FRAME};
pub use listener::{Admission, Incoming, Limits, Listener, Permit};
