//! What a test clears out of its box before it places its structure, as vanilla does: every entity
//! but the players, without drops.

use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::physics::Aabb;
use orewyn_shared::world::{ChunkPos, SavedEntity};

use super::shape::{dormant_box, placed_box};
use crate::kernel::entities::target_size;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The chunks around the box whose entities may reach into it: no hit box is wider.
pub(super) const REACH: i32 = 1;

/// The box of blocks of `size` at `origin`.
pub(super) fn area_of(origin: Pos, size: [i32; 3]) -> Aabb {
    let min = origin.map(f64::from);
    Aabb {
        min: min.into(),
        max: [0, 1, 2].map(|i| min[i] + f64::from(size[i])).into(),
    }
}

/// The chunks whose own entities may reach into the box of `size` at `origin`.
pub(super) fn chunks_of(origin: Pos, size: [i32; 3]) -> impl Iterator<Item = ChunkPos> {
    let low = ChunkPos::of_block(origin[0], origin[2]);
    let high = ChunkPos::of_block(origin[0] + size[0] - 1, origin[2] + size[2] - 1);
    (low.x - REACH..=high.x + REACH)
        .flat_map(move |x| (low.z - REACH..=high.z + REACH).map(move |z| ChunkPos { x, z }))
}

impl State {
    /// Takes away the entities whose hit box meets the box of `size` at `origin`.
    pub(crate) fn discard_entities(&mut self, world: &str, origin: Pos, size: [i32; 3]) {
        let area = area_of(origin, size);
        let running: Vec<EntityId> = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| {
                let kind = e.kind.info().map_or("", |k| k.name);
                let (width, height) = target_size(kind, e).unwrap_or_default();
                e.world() == world
                    && Aabb::of_entity(e.position.into(), width, height).intersects(&area)
            })
            .map(|(&id, _)| id)
            .collect();
        for id in running {
            // As a discard, it drops no lead.
            self.forget_leash(id);
            self.remove_entity(id);
        }
        self.discard_stored(world, origin, size, &area);
    }

    /// The same for what the chunks hold themselves, and for carts and blocks in the air.
    fn discard_stored(&mut self, world: &str, origin: Pos, size: [i32; 3], area: &Aabb) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let hung: Vec<(ChunkPos, [u8; 16])> = chunks_of(origin, size)
            .filter_map(|pos| Some((pos, chunks.full(pos)?.placed.clone()?)))
            .flat_map(|(pos, placed)| {
                let met = placed
                    .into_iter()
                    .filter(|one| placed_box(one, self.hanging_size(one)).intersects(area));
                met.map(move |one| (pos, one.uuid))
            })
            .collect();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        for (pos, uuid) in hung {
            chunks.remove_placed(pos, uuid);
        }
        let outside = |one: &SavedEntity| !dormant_box(one).intersects(area);
        for pos in chunks_of(origin, size) {
            chunks.retain_dormant(pos, outside);
        }
        for pos in chunks.boats.discard(area) {
            chunks.touch(pos);
        }
        for pos in chunks.carts.discard(area) {
            chunks.touch(pos);
        }
        for pos in chunks.falls.discard(area) {
            chunks.touch(pos);
        }
    }
}
