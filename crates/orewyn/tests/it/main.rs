//! The integration tests of `orewyn`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking, also in a shared helper"
)]

mod anvil_light;
mod anvil_world;
mod block_cases;
mod block_entities;
mod block_ticks;
mod block_uses;
mod blocks;
mod blocks_light;
mod chat;
mod chunk_cost;
mod chunks;
mod cluster_certs;
mod commands;
mod commands_blocks;
mod commands_typed;
mod common;
mod configs;
mod configuration;
mod console;
mod containers;
mod containers_experience;
mod containers_plugins;
mod containers_safety;
mod containers_station_events;
mod containers_stations;
mod convert;
mod crash;
mod day_cycle;
mod end_world;
mod entity_tracking;
mod falling;
mod fire;
mod fluids;
mod forwarding;
mod game_master_blocks;
mod game_rules;
mod gate;
mod growth;
mod hostile;
mod items;
mod locate_poi;
mod login;
mod movement;
mod movement_physics;
mod movement_unloaded;
mod nether_cost;
mod nether_vanilla_save;
mod nether_world;
mod operations;
mod play;
mod players;
mod plugins_blocks;
mod plugins_builds;
mod plugins_cache;
mod plugins_clients;
mod plugins_conflicts;
mod plugins_contracts;
mod plugins_database;
mod plugins_display;
mod plugins_events;
mod plugins_foundation;
mod plugins_generator;
mod plugins_graph;
mod plugins_harness;
mod plugins_http;
mod plugins_interaction;
mod plugins_islands;
mod plugins_limits;
mod plugins_loot;
mod plugins_menus;
mod plugins_npcs;
mod plugins_regions;
mod plugins_regions_bus;
mod plugins_regions_calls;
mod plugins_regions_merge;
mod plugins_regions_scope;
mod plugins_server_list;
mod plugins_status;
mod plugins_wasm_events;
mod plugins_worlds;
mod plugins_worlds_bus;
mod plugins_worlds_faults;
mod plugins_worlds_more;
mod portals;
mod portals_rules;
mod read_only;
#[path = "../../../orewyn-storage/tests/it/common/recordings.rs"]
mod recordings;
mod reference_worlds;
mod reload_components;
mod reload_players;
mod reload_replay;
mod reload_sets;
mod reload_sets_files;
mod reload_state;
mod reload_swap;
mod replay;
mod replay_chunks;
mod replay_failed;
mod replay_regions;
mod shutdown;
mod status;
#[path = "upgrade_world/support.rs"]
mod support;
mod swarm;
mod templates;
mod together;
mod upgrade_world;
mod vanilla_world;
