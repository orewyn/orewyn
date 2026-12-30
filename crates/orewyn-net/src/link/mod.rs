//! The link between two instances of one cluster. It moves opaque messages
//! over TCP with mutual TLS, agrees on a protocol version, frames with length
//! limits, applies backpressure through bounded queues and times out. It knows
//! no message meaning: the proxy protocol, cluster services and the proxy pair
//! put their own messages on it.
//!
//! - [`certs`] makes the cluster CA and the instance certificates.
//! - [`Identity`] loads the certificate and key of this instance.
//! - [`connect`] dials and [`Listener`] accepts; both give a [`Link`].
//! - [`certs::revoke`] takes one certificate back.
//! - [`token`] signs player identities and refuses old or repeated ones.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing)]

pub mod certs;
mod connection;
mod dated;
mod endpoint;
mod error;
pub mod frame;
pub mod handshake;
mod identity;
mod limits;
mod listener;
mod name;
mod revocation;
pub mod token;
mod trust;
mod validity;

pub use connection::{Link, LinkReceiver, LinkSender, TrySendError};
pub use endpoint::connect;
pub use error::LinkError;
pub use handshake::{Version, Versions};
pub use identity::Identity;
pub use limits::{HARD_MAX_FRAME, Limits};
pub use listener::{Incoming, Listener};
pub use name::{InstanceName, NameError, Peer, Role};
pub use revocation::RevocationList;
pub use trust::Trust;
