//! The Wasmtime plugin host: loads packages, links their imports to what
//! the manifest declares, isolates each plugin in its own store, and
//! limits its time and memory
//! ([ADR 0025](../../docs/adr/0025-wasmtime-version.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bindings;
mod boot;
mod byte_calls;
mod cache;
mod cell;
mod clock;
mod collect;
mod convert;
mod copy;
mod copy_state;
mod ctx;
pub mod db;
mod discover;
mod engine;
mod error;
mod events;
mod factory;
pub(crate) mod folders;
mod host_advancements;
mod host_api;
mod host_blocks;
mod host_bytes;
mod host_causes;
mod host_clients;
mod host_contracts;
mod host_data;
mod host_database;
mod host_dialogs;
mod host_display;
mod host_entities;
mod host_hidden;
mod host_images;
mod host_instance;
mod host_inventory;
mod host_items;
mod host_links;
mod host_loot;
mod host_menus;
mod host_npcs;
mod host_packs;
mod host_players;
mod host_plugin_data;
mod host_profiles;
mod host_queued;
mod host_recipes;
mod host_registry;
mod host_settings;
mod host_storage;
mod host_structures;
mod host_worlds;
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
mod val;
mod wasm_generator;
mod wasm_plugin;

pub use boot::{Host, LoadReport};
pub use error::BootError;
pub use events::PipelineSettings;
pub use host_profiles::PluginProfiles;
pub use locate::Locator;
pub use native::{Idle, NativeContext, NativeFoundation};
pub use prepare::Headless;
pub use render::Renderer;
pub use services::HostServices;
pub use wasm_generator::WasmGenerator;
