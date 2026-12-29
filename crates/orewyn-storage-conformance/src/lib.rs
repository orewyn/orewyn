//! What every world storage has to do: open, load, save, close, read only, keep what it does
//! not understand and survive a crash during a save
//! ([ADR-0436](../../../docs/adr/ADR-0436-a-conformance-suite-for-world-storages.md)).
//!
//! A test of a provider describes it as a [`Subject`] and calls [`check`].
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![allow(
    clippy::unwrap_used,
    clippy::panic,
    reason = "this crate is test code: a provider fails the suite by a panic"
)]

mod cases;
mod crash;
mod folder;
mod parts;
mod sample;

use orewyn_model::model::world_storage::WorldStorage;
use orewyn_shared::world::{Dimension, DimensionType, Formats};

pub use parts::Part;

/// A world storage under test.
pub struct Subject<'a> {
    /// A new provider, as after a restart: it shares only the disk with the ones before it.
    pub provider: &'a dyn Fn() -> Box<dyn WorldStorage>,
    /// The name of a world in an empty folder, for its `path` setting, such as `world.polar`.
    pub path: &'a str,
    /// How the chunks of the provider's registries are stored.
    pub formats: Formats,
    /// Two block states of those registries, other than air (state 0).
    pub blocks: [u32; 2],
    /// Two biomes of those registries.
    pub biomes: [u32; 2],
    /// What the format cannot hold. The suite checks that each of these is lost, and that
    /// [`WorldStorage::losses`] reports it, so that the list stays true.
    pub cannot: &'a [Part],
}

/// The ID under which the suite opens its worlds.
const WORLD: &str = "orewyn:world";

fn overworld() -> DimensionType {
    DimensionType {
        id: DimensionType::OVERWORLD.to_owned(),
        extent: Dimension::OVERWORLD,
        logical_height: 384,
        has_ceiling: false,
        ambient_light: 0.0,
    }
}

/// Runs the suite. It panics at the first thing that the provider gets wrong.
///
/// Call it from a `#[test]` function of its own, and run the tests on threads, which is the
/// default: the crash case runs that test again in a child process, by the name of its
/// thread, and kills the child while it saves.
pub fn check(subject: &Subject<'_>) {
    // In the child process this never returns.
    crash::write_until_killed(subject);
    cases::a_new_world_is_empty(subject);
    cases::saved_chunks_come_back(subject);
    cases::a_second_save_replaces_a_chunk(subject);
    cases::the_seed_and_the_spawn_are_kept(subject);
    cases::a_read_only_world_is_not_written(subject);
    for part in Part::ALL {
        cases::a_part_is_kept_or_reported(subject, part);
    }
    crash::a_killed_save_leaves_whole_chunks(subject);
}
