//! What an explosion does to end crystals: it takes away those it reaches, and they do not
//! explode in turn.

use orewyn_shared::world::SavedPlaced;
use orewyn_shared::world::physics::{Aabb, Physics};

use super::entities::impact;
use super::{Blast, Blasted};
use crate::kernel::crystal::SIZE;
use crate::kernel::tick::State;

impl State {
    pub(super) fn break_crystals(&mut self, world: &str, blast: Blast, physics: &dyn Physics) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let reached: Vec<SavedPlaced> = self
            .crystals(world)
            .filter(|c| {
                let body = Aabb::of_entity(c.position.into(), SIZE, SIZE);
                impact(blast, chunks, physics, c.position.into(), 0.0, body).is_some()
            })
            .collect();
        for crystal in reached {
            self.blast_harm(world, Blasted::Crystal(crystal.uuid), blast.owner);
        }
    }
}
