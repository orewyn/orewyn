//! Which clients hear of which falling blocks.

use std::collections::BTreeSet;

use orewyn_model::Tracked;
use uuid::Uuid;

use super::{Fallers, chunk_at};
use crate::partition::Position;
use crate::store::EntityId;
use crate::tick::State;

/// Vanilla's tracking range of a falling block: 10 chunks.
const RANGE: f64 = 160.0;

/// The falling blocks that one client was told of.
pub(crate) type Shown = BTreeSet<Uuid>;

impl State {
    /// Tells a client at `at` which falling blocks came into its view and which left.
    ///
    /// `ponytail:` every viewer checks every falling block of its world. Upgrade path: entity
    /// tracking of 0.3.0.
    pub(crate) fn follow_falls(
        &self,
        viewer: EntityId,
        shown: &mut Shown,
        (world, at): (&str, &Position),
        range: f64,
        out: &mut Vec<Tracked>,
    ) {
        let (Some(chunks), Some(stream)) = (self.chunks.get(world), self.streams.get(&viewer))
        else {
            return;
        };
        let mut visible = Shown::new();
        for (id, f) in chunks.falls.iter() {
            let (dx, dz) = (f.position[0] - at.x, f.position[2] - at.z);
            let range = range.min(RANGE);
            if dx.mul_add(dx, dz * dz) > range * range || !stream.sees(world, chunk_at(f.position))
            {
                continue;
            }
            let uuid = Fallers::uuid(world, id);
            visible.insert(uuid);
            if !shown.contains(&uuid) {
                out.push(Tracked::SpawnFalling {
                    uuid,
                    state: f.state,
                    position: f.position,
                    velocity: [0.0, f.velocity, 0.0],
                });
            }
        }
        out.extend(shown.difference(&visible).map(|&u| Tracked::Despawn(u)));
        *shown = visible;
    }
}
