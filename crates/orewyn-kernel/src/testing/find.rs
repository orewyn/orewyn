//! The test instance blocks around a point, for `/test`.

use orewyn_shared::world::behaviour::{BlockView, Pos};

use super::place::{OFFSET, around};
use crate::kernel::tick::State;
use crate::model::{MAX_STRUCTURE_SIDE, TestInstance};

/// Whether the block at `pos` and the box of a structure of `size` there, with its
/// barriers, are all `loaded`.
pub(crate) fn loaded_with(pos: Pos, size: [i32; 3], loaded: impl Fn(Pos) -> bool) -> bool {
    std::iter::once(pos)
        .chain(around(pos, size, true))
        .all(loaded)
}

/// The squared distance between two blocks.
fn distance(a: Pos, b: Pos) -> i64 {
    (0..3).map(|i| i64::from(a[i].abs_diff(b[i])).pow(2)).sum()
}

impl State {
    /// The test instance blocks of the loaded chunks within `radius` blocks of `from`,
    /// the nearest first.
    pub(crate) fn tests_near(&self, world: &str, from: Pos, radius: i32) -> Vec<Pos> {
        let Some(chunks) = self.chunks.get(world) else {
            return Vec::new();
        };
        let reach = i64::from(radius).pow(2);
        let mut found: Vec<Pos> = chunks
            .block_entity_positions()
            .filter(|p| distance(*p, from) <= reach)
            .filter(|p| self.name_of_block(world, *p) == Some("minecraft:test_instance_block"))
            .collect();
        found.sort_by_key(|p| (distance(*p, from), *p));
        found
    }

    /// The settings of the test instance block at `pos`.
    pub(crate) fn test_instance_at(&self, world: &str, pos: Pos) -> Option<TestInstance> {
        let nbt = self.chunks.get(world)?.block_entity(pos)?;
        Some(self.container_format(world)?.read_test_instance(nbt))
    }

    /// Whether the block at `pos` and the box of a structure of `size` there, with its
    /// barriers, are in loaded chunks.
    pub(crate) fn test_fits(&self, world: &str, pos: Pos, size: [i32; 3]) -> bool {
        self.chunks
            .get(world)
            .is_some_and(|c| loaded_with(pos, size, |p| c.state(p).is_some()))
    }

    /// Takes away the test instance block at `pos`, its barriers and what stands in its
    /// structure's box, as vanilla's `/test clear` does.
    pub(crate) fn clear_test(&mut self, world: &str, pos: Pos) {
        let data = self.test_instance_at(world, pos).unwrap_or_default();
        let test = self.turned_test(&data);
        // The block entity is a player's to write, so its size is kept to a structure's.
        let size = test
            .and_then(|t| t.world_size())
            .unwrap_or_else(|| data.rotation.size(data.size))
            .map(|v| v.clamp(0, MAX_STRUCTURE_SIDE));
        self.remove_barriers(world, pos, size);
        let mut space: Vec<Pos> = around(pos, size, false).collect();
        space.push(pos);
        // Quietly, so that nothing drops.
        self.set_blocks_to(world, &space, "minecraft:air", false);
        let origin = [0, 1, 2].map(|i| pos[i] + OFFSET[i]);
        self.discard_entities(world, origin, size);
    }
}
