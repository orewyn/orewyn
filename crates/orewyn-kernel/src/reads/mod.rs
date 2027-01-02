//! What plugins read of entities in the next tick: their own entities, the values and eye
//! heights of every entity and the boxes that rays hit.
//!
//! Each is a map that stays from tick to tick, and only what changed is written to it, so an
//! entity that stands still costs nothing
//! ([ADR-0576](../../../../docs/adr/ADR-0576-publish-what-changed.md)). The entity table and
//! the store say what changed. A debug build builds each map again from nothing and compares,
//! so a change that goes past them fails the tests.

mod attributes;
mod eyes;
mod named;
mod rides;
mod tags;
mod targets;
mod views;

mod loose;

pub(crate) use named::Spawned;

use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What was published last, to find what to take away again.
#[derive(Debug, Default)]
pub(crate) struct Reads {
    views: views::Views,
    named: named::Named,
    targets: targets::Targets,
    tags: tags::Tagged,
    eyes: eyes::Eyes,
    attributes: attributes::Published,
    rides: rides::Rides,
}

impl State {
    /// Publishes what plugins read of entities in the next tick.
    pub(crate) fn publish_reads(&mut self) {
        self.publish_spawned_names();
        let changed = self.changed_entities();
        self.publish_views(&changed);
        self.publish_named_entities(&changed);
        self.publish_targets(&changed);
        self.publish_placed();
        self.publish_mobs();
        self.publish_loose();
        self.publish_carts();
        self.publish_clouds();
        self.publish_leashes();
        self.publish_tags();
        self.publish_chunked_tags();
        self.publish_eyes(&changed);
        self.publish_attributes(&changed);
        self.publish_seatings(&changed);
    }

    /// The entities that changed since the last tick, each once. Some may be gone, and some
    /// may be players.
    fn changed_entities(&mut self) -> Vec<EntityId> {
        let mut changed = self.entities.all.take_changed();
        match self.store.take_changed() {
            Some(of_components) => changed.extend(of_components),
            None => changed.extend(self.entities.all.iter().map(|(&id, _)| id)),
        }
        changed.sort_unstable();
        changed.dedup();
        changed
    }

    /// Every entity of the table, for a map that is published for the first time.
    fn all_entities(&self) -> Vec<EntityId> {
        self.entities.all.iter().map(|(&id, _)| id).collect()
    }
}
