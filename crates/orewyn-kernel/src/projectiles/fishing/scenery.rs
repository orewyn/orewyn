//! What a bobber can hang on that lives with its chunk: the placed entities, and the blocks
//! in the air.

use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{PlacedBody, SavedPlaced, Stand};

use crate::kernel::events::wire::{HitTarget, TargetEntity};
use crate::kernel::falling::{FALL_SIZE, Faller, Fallers};
use crate::kernel::store::EntityId;
use crate::kernel::structure_blocks::{placed_box, placed_size};
use crate::kernel::targets::vanilla;
use crate::kernel::tick::State;

impl State {
    /// The armour stands, hanging entities, cushions, end crystals, falling blocks and primed
    /// TNT that a bobber can hang on, with their boxes.
    pub(super) fn scenery_boxes(&self, world: &str) -> Vec<(EntityId, Aabb)> {
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let placed = chunks
            .placed_chunks()
            .flat_map(|c| c.placed.clone().unwrap_or_default())
            .filter(pickable)
            .filter_map(|p| {
                let id = self.placed_number(world, p.uuid)?;
                Some((id, placed_box(&p, self.hanging_size(&p))))
            });
        let falls = chunks.falls.iter().filter_map(|(number, f)| {
            let id = self.tracking.fall_id(world, number)?;
            Some((id, Aabb::of_entity(f.position.into(), FALL_SIZE, FALL_SIZE)))
        });
        placed.chain(falls).collect()
    }

    /// The place and height of the placed entity or block in the air that clients know as
    /// `target` in `world`.
    pub(super) fn scenery_hang(&self, world: &str, target: EntityId) -> Option<([f64; 3], f64)> {
        if let Some(uuid) = self.placed_uuid(world, target) {
            let placed = self.placed_by_uuid(world, uuid)?;
            let [_, height] = placed_size(&placed, self.hanging_size(&placed));
            return Some((placed.position.into(), height));
        }
        let (_, faller) = self.faller(world, target)?;
        Some((faller.position, FALL_SIZE))
    }

    /// Adds `way` to the speed of the block in the air that clients know as `target`.
    pub(super) fn shove_faller(&mut self, world: &str, target: EntityId, way: [f64; 3]) {
        let number = self.tracking.fall_number(world, target.0);
        if let (Some(number), Some(chunks)) = (number, self.chunks.get_mut(world))
            && let Some(at) = chunks.falls.shove(number, way)
        {
            chunks.touch(at);
        }
    }

    /// The block in the air that clients know as `target`, for plugins: no other hit or use
    /// meets one.
    pub(super) fn faller_target(&self, world: &str, target: EntityId) -> Option<HitTarget> {
        let (number, faller) = self.faller(world, target)?;
        let kind = if faller.fuse.is_some() {
            "tnt"
        } else {
            "falling_block"
        };
        Some(HitTarget::Entity(TargetEntity {
            uuid: Fallers::uuid(world, number).as_u128(),
            ..vanilla(kind, faller.position)
        }))
    }

    fn faller(&self, world: &str, target: EntityId) -> Option<(u64, &Faller)> {
        let number = self.tracking.fall_number(world, target.0)?;
        let mut falls = self.chunks.get(world)?.falls.iter();
        falls.find(|&(n, _)| n == number)
    }
}

/// As vanilla's `isPickable`: every placed entity but a marker armour stand.
fn pickable(placed: &SavedPlaced) -> bool {
    !matches!(&placed.body, PlacedBody::Stand(s) if s.flags & Stand::MARKER != 0)
}
