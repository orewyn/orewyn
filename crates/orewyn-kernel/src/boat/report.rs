//! The boats as others see them: where clients know them to be, and what plugins learn when
//! one appears or goes (`orewyn:world/entity-spawned` and `entity-removed`).

use orewyn_shared::world::BoatKind;

use super::Boats;
use crate::kernel::entities::{REMOVED, SPAWNED};
use crate::kernel::plugin_input::{EventEntity, WorldEvent};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use orewyn_contracts::contracts::Handle;

/// The boats that there are, by world and number, with what they are and where they were.
pub(crate) type Seen = std::collections::BTreeMap<(String, u64), (BoatKind, [f64; 3])>;

impl State {
    /// The boats of `world` that clients know, with where they are.
    pub(crate) fn known_boats(&self, world: &str) -> Vec<(EntityId, [f64; 3])> {
        let boats = self.chunks.get(world).into_iter();
        boats
            .flat_map(|c| c.boats.iter())
            .filter_map(|(number, b)| Some((self.tracking.boat_id(world, number)?, b.position)))
            .collect()
    }

    /// Tells plugins about the boats that appeared and went since the last pass, which `now`
    /// lists all of.
    pub(crate) fn report_boats(&mut self, now: Seen) {
        let before = std::mem::replace(&mut self.tracking.boats_seen, now);
        let (appears, goes) = (self.watched(SPAWNED), self.watched(REMOVED));
        let now = &self.tracking.boats_seen;
        let gone = before
            .iter()
            .filter(|(key, _)| goes && !now.contains_key(*key));
        let new = now
            .iter()
            .filter(|(key, _)| appears && !before.contains_key(*key));
        let events: Vec<WorldEvent> = gone
            .map(|boat| event(REMOVED, boat))
            .chain(new.map(|boat| event(SPAWNED, boat)))
            .collect();
        self.pending_events.extend(events);
    }
}

fn event(
    name: &'static str,
    (&(ref world, number), &(kind, position)): (&(String, u64), &(BoatKind, [f64; 3])),
) -> WorldEvent {
    let id = kind.id();
    WorldEvent {
        event: name,
        // No player: a handle that is never live.
        player: Handle {
            slot: u32::MAX,
            generation: 0,
        },
        world: world.clone(),
        other: String::new(),
        entity: Some(EventEntity {
            kind: id.strip_prefix("minecraft:").unwrap_or(id).to_owned(),
            plugin: String::new(),
            number: 0,
            uuid: Boats::uuid(world, number).as_u128(),
            position,
        }),
        chunk: None,
    }
}
