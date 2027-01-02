//! The Wasmtime plugin host: loads packages, links their imports to what
//! the manifest declares, isolates each plugin in its own store, and
//! limits its time and memory
//! ([ADR-0023](../../docs/adr/ADR-0023-wasmtime-version.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]
// Code that answers a plugin does not panic on an index: a panic ends the process.
#![deny(clippy::indexing_slicing)]

// The paths that `orewyn` gives these modules stay valid inside the crate.
use orewyn_config as config;
use orewyn_kernel as kernel;
use orewyn_model::{extraction, model, version};
use orewyn_storage as storage;

/// The plugins of `orewyn-contracts`, and this crate as their host.
mod plugin {
    pub(crate) use crate as host;
    pub(crate) use orewyn_contracts::*;
}

mod allow;
mod backoff;
mod bindings;
mod boot;
mod cache;
mod cell;
mod claim_call;
mod clock;
mod cluster_serve;
mod collect;
mod compile;
mod compile_threads;
mod convert;
mod copy;
mod copy_calls;
mod copy_state;
mod ctx;
pub use orewyn_database as db;
mod deadline;
mod declared;
mod discover;
mod engine;
mod error;
mod events;
pub mod folders;
mod giving_call;
mod host_access;
mod host_advancements;
mod host_api;
mod host_biomes;
mod host_blocks;
mod host_bulk;
mod host_cache;
mod host_causes;
mod host_clients;
mod host_cluster;
mod host_commands;
mod host_data;
mod host_data_packs;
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
mod host_level;
mod host_links;
mod host_loot;
mod host_maps;
mod host_menus;
mod host_nbt;
mod host_nearest;
mod host_npcs;
mod host_old_chunks;
mod host_pack_manage;
mod host_packs;
mod host_permissions;
mod host_placeholders;
mod host_players;
mod host_plugin_data;
mod host_profiles;
mod host_progress;
mod host_queued;
mod host_recipes;
mod host_registry;
mod host_saved_structures;
mod host_scoreboard;
mod host_settings;
mod host_storage;
mod host_structures;
mod host_telemetry;
mod host_tests;
mod host_vanilla;
mod host_views;
mod host_world_read;
mod host_world_settings;
mod host_worlds;
mod item_cost;
mod jobs;
mod later;
mod lifecycle;
mod limits;
mod linker;
mod load;
mod locate;
mod native;
mod numbers;
mod plan;
mod precompile;
mod preload;
mod prepare;
mod provider;
mod reload;
mod render;
mod required;
mod seen;
mod send;
mod services;
mod setup;
mod shared;
mod shared_cache;
mod spares;
mod start;
mod station_call;
mod status;
mod telemetry;
mod traps;
mod typed;
mod val;
mod wasm_generator;
mod wasm_mobs;
mod wasm_plugin;
mod written;

pub use boot::{Host, LoadReport};
pub use cluster_serve::serve as serve_cluster_call;
pub use declared::{Declared, Refusal, RegistryData, declared_data};
pub use error::BootError;
pub use events::{PathData, PathSource, PipelineSettings};
pub use host_cluster::ClusterCalls;
pub use host_cluster::{ClusterCall, MAX_CALL_BYTES};
pub use host_data_packs::PackFiles;
pub use host_fetch::PluginFetch;
pub use host_pack_manage::PackReload;
pub use host_profiles::PluginProfiles;
pub use host_vanilla::VanillaFiles;
pub use jobs::JobPool;
pub use locate::Locator;
pub use native::{Idle, NativeContext, NativePlugin};
pub use precompile::precompile;
pub use prepare::Headless;
pub use render::Renderer;
pub use services::HostServices;
pub use telemetry::PluginTelemetry;
pub use wasm_generator::WasmGenerator;
pub use wasm_mobs::WasmMobs;
