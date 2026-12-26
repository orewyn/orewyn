//! The integration tests of `orewyn-storage`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking, also in a shared helper"
)]

mod anvil_animals_parity;
mod anvil_blending_half_made;
mod anvil_blending_parity;
pub(crate) mod anvil_blending_storage;
mod anvil_block_entity_parity;
mod anvil_crash;
mod anvil_entities;
mod anvil_entity_coverage;
mod anvil_entity_reference;
mod anvil_features_parity;
mod anvil_light_parity;
mod anvil_mangrove_parity;
mod anvil_placed;
mod anvil_session_lock;
pub(crate) mod anvil_storage;
mod anvil_structure_blocks_parity;
mod anvil_structure_parity;
mod anvil_structure_terrain_parity;
mod anvil_terrain_parity;
mod anvil_vanilla_reference;
mod common;
mod convert_resume;
#[path = "reference/diff.rs"]
mod diff;
mod linear_reference;
mod linear_storage;
mod parity;
mod read_only;
#[path = "features_parity/replay.rs"]
mod replay;
mod slime_old;
mod slime_tool;
#[path = "structure_parity/blocks.rs"]
mod structure_blocks;
#[path = "structure_parity/carts.rs"]
mod structure_carts;
#[path = "structure_parity/groups.rs"]
mod structure_groups;
#[path = "structure_parity/nbt.rs"]
mod structure_nbt;
#[path = "features_parity/tally.rs"]
mod tally;
mod upgrade_reference;
mod upgrade_reference_block_entities;
mod upgrade_reference_entities;
