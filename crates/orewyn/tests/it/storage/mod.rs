//! The integration tests of `orewyn-storage`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod anvil_crash;
mod anvil_entity_reference;
#[path = "../../../../orewyn-anvil/tests/it/helpers.rs"]
pub(crate) mod anvil_helpers;
mod anvil_vanilla_reference;
pub(crate) mod common;
mod convert_resume;
#[path = "reference/diff.rs"]
mod diff;
mod linear_storage;
mod player_dimensions;
mod polar_losses;
mod prepared_data;
mod read_only;
mod upgrade_reference;
mod upgrade_reference_block_entities;
mod upgrade_reference_entities;
