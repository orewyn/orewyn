//! A Java Edition client built on the generated codecs, for tests.
//!
//! It speaks the client side of the protocol, so tests observe exactly what
//! a vanilla client would.
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod client;
mod error;
mod status;

pub use client::TestClient;
pub use error::ClientError;

/// The protocol crate, so tests can name packets and types without
/// depending on it directly.
pub use loam_protocol as protocol;
