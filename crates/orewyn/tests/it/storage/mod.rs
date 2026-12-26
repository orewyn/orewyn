//! The integration tests of `orewyn-storage`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking, also in a shared helper"
)]

pub(crate) mod anvil_blending_storage;
mod anvil_crash;
mod anvil_entities;
mod anvil_entity_coverage;
mod anvil_entity_reference;
mod anvil_placed;
mod anvil_session_lock;
pub(crate) mod anvil_storage;
mod anvil_vanilla_reference;
mod common;
mod convert_resume;
#[path = "reference/diff.rs"]
mod diff;
mod linear_reference;
mod linear_storage;
mod read_only;
mod slime_old;
mod slime_tool;
mod upgrade_reference;
mod upgrade_reference_block_entities;
mod upgrade_reference_entities;
