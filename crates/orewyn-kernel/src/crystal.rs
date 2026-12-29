//! End crystals that are hit: any blow, shot or blast takes one away, and all but a blast
//! set off its explosion ([ADR-0506](../../../docs/adr/ADR-0506-end-crystals.md)).

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{ChunkPos, PlacedBody, SavedPlaced};

use crate::kernel::explosion::{Blast, ToBlocks};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::GameMode;

/// The width and the height of a crystal.
pub(crate) const SIZE: f64 = 2.0;
/// The radius of its explosion.
const RADIUS: f32 = 6.0;

impl State {
    /// The crystals of the loaded chunks of `world`.
    pub(crate) fn crystals(&self, world: &str) -> impl Iterator<Item = SavedPlaced> {
        let chunks = self.chunks.get(world).into_iter();
        chunks
            .flat_map(crate::kernel::chunks::WorldChunks::placed_chunks)
            .flat_map(|c| c.placed.clone().unwrap_or_default())
            .filter(|p| matches!(p.body, PlacedBody::Crystal { .. }))
    }

    /// The crystals that a thing can hit, with their boxes.
    pub(crate) fn crystal_boxes(&self, world: &str) -> impl Iterator<Item = (EntityId, Aabb)> {
        self.crystals(world).filter_map(|c| {
            let id = self.placed_number(world, c.uuid)?;
            Some((id, Aabb::of_entity(c.position.into(), SIZE, SIZE)))
        })
    }

    pub(crate) fn crystal(&self, world: &str, target: EntityId) -> Option<SavedPlaced> {
        let uuid = self.placed_uuid(world, target)?;
        self.crystals(world).find(|c| c.uuid == uuid)
    }

    pub(crate) fn remove_crystal(&mut self, world: &str, crystal: &SavedPlaced) {
        #[allow(
            clippy::cast_possible_truncation,
            reason = "a block coordinate; saturates"
        )]
        let [x, z] = [crystal.position.x, crystal.position.z].map(|v| v.floor() as i32);
        if let Some(chunks) = self.chunks.get_mut(world) {
            chunks.remove_placed(ChunkPos::of_block(x, z), crystal.uuid);
        }
    }

    /// Sets off the crystal that clients know as `target`, hit by `by`. `false` if it is none.
    pub(crate) fn hit_crystal(
        &mut self,
        world: &str,
        target: EntityId,
        by: Option<EntityId>,
    ) -> bool {
        let Some(crystal) = self.crystal(world, target) else {
            return false;
        };
        self.remove_crystal(world, &crystal);
        let blast = Blast {
            center: crystal.position.into(),
            radius: RADIUS,
            decay: true,
            owner: by,
            mob: None,
            entity: Some("end_crystal"),
            respawn_point: false,
            spares_rails: false,
            to_blocks: ToBlocks::default(),
        };
        self.blocks.blasts.push_back((world.to_owned(), blast));
        true
    }

    /// The attack packet of a player on a crystal. `false` if `target` is none.
    pub(crate) fn attack_crystal(&mut self, player: EntityId, target: EntityId) -> bool {
        let Some(world) = self.members.get(&player).cloned() else {
            return false;
        };
        let Some(crystal) = self.crystal(&world, target) else {
            return false;
        };
        if self.mode_of(player) != GameMode::Spectator
            && !self.deaths.is_dead(player)
            && self.attack_reaches(player, Aabb::of_entity(crystal.position.into(), SIZE, SIZE))
        {
            self.hit_crystal(&world, target, Some(player));
        }
        true
    }
}
