//! The Java Edition connection state machine.
//!
//! Each protocol state is its own type, and a connection moves from one to
//! the next by value, so a packet can only be sent in its own state
//! ([ADR-0006](../../docs/adr/ADR-0006-typestate-connection.md)). This crate
//! and `orewyn-protocol` are the only ones that know Java packet types
//! ([ADR-0005](../../docs/adr/ADR-0005-one-protocol-variant-behind-the-edge.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing, clippy::string_slice)]

// The paths the modules had inside `orewyn`.
use crate as edge;
use orewyn_model::model;
use orewyn_net as net;
use orewyn_protocol as protocol;
use orewyn_telemetry as telemetry;

mod chunk_wire;
mod components;
mod context;
mod driver;
mod error;
pub mod forwarding;
mod frame_cache;
mod io;
mod join;
mod rate;
mod registries;
mod roster;
pub use roster::Member;
mod directory;
mod sessions;
mod shared;
mod states;
mod text;
mod throttle;

pub use crate::model::RegistrySync;
pub use chunk_wire::chunk_payload;
pub use components::ComponentCodec;
pub use context::{Auth, ChatSigning, EdgeContext, EdgeSettings};
pub use driver::serve;
pub use error::EdgeError;
pub use join::{CodeOfConduct, ResourcePack};
pub use shared::Shared;
pub use states::external::Target;
// For the benchmark of a join.
#[doc(hidden)]
pub use states::chunks::queue::ChunkQueue;

/// The release this edge speaks, such as `26.4.1`; the vanilla data must match it.
pub use crate::protocol::{PROTOCOL_VERSION, VERSION_NAME};
