//! Advancements and statistics.
//!
//! A [`Catalogue`] holds every advancement, vanilla's and those of plugins, with
//! an index from trigger subjects to criteria. A [`Progress`] is one player's
//! state: it takes [`TriggerEvent`]s, grants criteria, and produces the changes a
//! client has to hear about as neutral data. [`Stats`] is the counter store.
//! Both read and write the per-player JSON files that vanilla writes.

pub mod catalogue;
mod error;
mod fact;
mod id;
pub mod player;
pub mod predicate;
pub mod stats;
mod tags;
mod time;
pub mod trigger;

pub use catalogue::{AdvIdx, Advancement, Catalogue};
pub use error::Error;
pub use fact::Fact;
pub use id::Id;
pub use player::{Outcome, Progress, Update};
pub use stats::{StatType, Stats};
pub use tags::{TagKind, Tags};
pub use time::Timestamp;
pub use trigger::{Trigger, TriggerEvent};

/// The data version of the files this crate writes: `world_version` of 26.4.1.
///
/// ponytail: older files are read as they are, without vanilla's data fixers.
/// Upgrade path: run them through `crate::storage::upgrade` before loading.
pub const DATA_VERSION: i64 = 5141;
