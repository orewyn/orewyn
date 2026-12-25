//! The Wasmtime plugin host: loads packages, links their imports to what
//! the manifest declares, isolates each plugin in its own store, and
//! limits its time and memory
//! ([ADR 0025](../../docs/adr/0025-wasmtime-version.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]
// Code that answers a plugin does not panic on an index: a panic ends the process.
#![deny(clippy::indexing_slicing)]

mod allow;
mod bindings;
mod boot;
mod cache;
mod cell;
mod clock;
mod cluster_serve;
mod collect;
mod convert;
mod copy;
mod copy_calls;
mod copy_state;
mod ctx;
pub mod db;
mod deadline;
mod discover;
mod engine;
mod error;
mod events;
mod factory;
pub(crate) mod folders;
mod host_advancements;
mod host_api;
mod host_blocks;
mod host_causes;
mod host_clients;
mod host_cluster;
mod host_data;
mod host_database;
mod host_dialogs;
mod host_display;
mod host_entities;
mod host_fetch;
mod host_hidden;
mod host_images;
mod host_instance;
mod host_inventory;
mod host_items;
mod host_jobs;
mod host_links;
mod host_loot;
mod host_menus;
mod host_npcs;
mod host_packs;
mod host_placeholders;
mod host_players;
mod host_plugin_data;
mod host_profiles;
mod host_progress;
mod host_queued;
mod host_recipes;
mod host_registry;
mod host_settings;
mod host_storage;
mod host_structures;
mod host_telemetry;
mod host_world_read;
mod host_world_settings;
mod host_worlds;
mod jobs;
mod later;
mod lifecycle;
mod linker;
mod load;
mod locate;
mod native;
mod placement;
mod plan;
mod preload;
mod prepare;
mod region_guard;
mod reload;
mod render;
mod routed;
mod services;
mod setup;
mod spares;
mod start;
mod telemetry;
mod typed;
mod val;
mod wasm_generator;
mod wasm_plugin;

pub use boot::{Host, LoadReport};
pub(crate) use cluster_serve::serve as serve_cluster_call;
pub use error::BootError;
pub use events::PipelineSettings;
pub use host_cluster::ClusterCalls;
pub(crate) use host_cluster::{ClusterCall, MAX_CALL_BYTES};
pub use host_fetch::PluginFetch;
pub use host_profiles::PluginProfiles;
pub use jobs::JobPool;
pub use locate::Locator;
pub use native::{Idle, NativeContext, NativeFoundation};
pub use prepare::Headless;
pub use render::Renderer;
pub use services::HostServices;
pub use telemetry::PluginTelemetry;
pub use wasm_generator::WasmGenerator;
