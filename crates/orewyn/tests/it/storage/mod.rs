//! The integration tests of `orewyn-storage`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).
#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    reason = "a test fails by panicking, also in a shared helper"
)]

mod anvil_crash;
mod anvil_entity_reference;
#[path = "../../../../orewyn-anvil/tests/it/helpers.rs"]
pub(crate) mod anvil_helpers;
mod anvil_vanilla_reference;
mod common;
mod convert_resume;
#[path = "reference/diff.rs"]
mod diff;
mod linear_reference;
mod linear_storage;
mod read_only;
mod upgrade_reference;
mod upgrade_reference_block_entities;
mod upgrade_reference_entities;
