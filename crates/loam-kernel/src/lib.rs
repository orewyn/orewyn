//! The kernel: the entity and component store, the 20 TPS tick loop, the
//! queries that give plugins their data, and the plugin scheduler.
//!
//! The kernel knows no Java packet and no Wasmtime. The edge reaches it
//! through the bounded channels of `loam-model`; plugins reach it through
//! the [`PluginInstance`] trait
//! ([ADR 0028](../../docs/adr/0029-tick-loop-and-channels.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod actions;
mod chunks;
mod client_ops;
mod config;
mod copies;
mod copy_ops;
mod event_settings;
pub mod events;
mod handles;
mod kernel;
mod lifecycle;
mod partition;
mod pipeline;
mod plugin;
mod plugin_input;
mod presence;
mod query;
pub mod region;
pub mod reload;
pub mod replay;
mod slot;
mod stats;
mod store;
mod tick;
mod traps;
mod world_plugin;
mod worlds;
mod writes;

pub mod players;

pub use chunks::{
    BlockWrite, ChunkWorld, CopyRequest, Providers, Report, Settings, Template, TemplateWorlds,
    WorldChunks, Written, storage_key,
};
pub use config::KernelConfig;
pub use event_settings::EventSettings;
pub use handles::{SharedHandles, Target};
pub use kernel::{Kernel, KernelParts, Recording};
pub use lifecycle::{ENTERED, LEFT};
pub use loam_contracts::Registry;
pub use plugin::{
    BusMessage, ColumnInput, Command, CopyFactory, Hook, PluginFault, PluginInstance, QueryInput,
    ScopeContext, TickInput, TickOutput, WorldEvent, WriteColumn,
};
pub use query::{QueryState, matching_rows, pack_column};
pub use slot::PluginSlot;
pub use stats::KernelStats;
pub use store::{ComponentArray, EntityId, Store, StoreError};
pub use tick::pool::{Pool, spawn_thread};
pub use tick::{JOIN, LOGIN, PING};
pub use world_plugin::WorldPlugin;
pub use worlds::{
    BlocksKind, ClientOp, ClientRow, MAX_WRITES, Sender, Sent, WorldLimits, WorldRow, Worlds,
    check_template_path,
};
