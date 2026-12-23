//! The integration tests of `loam-storage`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking, also in a shared helper"
)]

mod anvil_block_entity_parity;
mod anvil_crash;
mod anvil_entity_coverage;
mod anvil_entity_reference;
mod anvil_features_parity;
mod anvil_light_parity;
mod anvil_portal_parity;
mod anvil_session_lock;
mod anvil_storage;
mod anvil_structure_parity;
mod anvil_structure_terrain_parity;
mod anvil_temple_parity;
mod anvil_terrain_parity;
mod anvil_vanilla_reference;
mod anvil_village_parity;
#[path = "features_parity/baseline.rs"]
mod baseline;
mod common;
#[path = "reference/diff.rs"]
mod diff;
mod parity;
mod piece_parity;
mod read_only;
#[path = "features_parity/replay.rs"]
mod replay;
#[path = "structure_parity/nbt.rs"]
mod structure_nbt;
#[path = "features_parity/tally.rs"]
mod tally;
mod upgrade_reference;
mod upgrade_reference_block_entities;
