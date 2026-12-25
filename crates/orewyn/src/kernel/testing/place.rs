//! The structure of a test in the world, with the barriers around it.

use orewyn_shared::world::behaviour::{Pos, StructureRotation};

use crate::kernel::structure_blocks::Stamp;
use crate::kernel::tick::State;
use crate::model::Structure;

/// Where the structure starts, from its test instance block.
pub(super) const OFFSET: Pos = [0, 1, 1];

/// The blocks of the structure of the block at `at`, and with `shell` those around it.
pub(super) fn around(at: Pos, size: [i32; 3], shell: bool) -> impl Iterator<Item = Pos> {
    let low = [0, 1, 2].map(|i| at[i] + OFFSET[i] - i32::from(shell));
    let high = [0, 1, 2].map(|i| at[i] + OFFSET[i] + size[i] - 1 + i32::from(shell));
    (low[0]..=high[0]).flat_map(move |x| {
        (low[1]..=high[1]).flat_map(move |y| (low[2]..=high[2]).map(move |z| [x, y, z]))
    })
}

pub(super) fn inside(at: Pos, size: [i32; 3], p: Pos) -> bool {
    (0..3).all(|i| (0..size[i]).contains(&(p[i] - at[i] - OFFSET[i])))
}

impl State {
    /// With `updates` the blocks around hear of it and a block that loses its support drops.
    pub(super) fn set_blocks_to(&mut self, world: &str, at: &[Pos], name: &str, updates: bool) {
        let registry = self.chunks.get(world).and_then(|c| c.registry());
        if let Some(state) = registry.and_then(|r| r.state_id(name, &[])) {
            let blocks: Vec<(Pos, u32)> = at.iter().map(|p| (*p, state)).collect();
            self.write_blocks(world, &blocks, updates);
        }
    }

    pub(super) fn remove_barriers(&mut self, world: &str, pos: Pos, size: [i32; 3]) {
        let barriers: Vec<Pos> = around(pos, size, true)
            .filter(|p| self.name_of_block(world, *p) == Some("minecraft:barrier"))
            .collect();
        self.set_blocks_to(world, &barriers, "minecraft:air", true);
    }

    /// Takes the barriers away and places the structure anew.
    pub(super) fn place_test(
        &mut self,
        world: &str,
        pos: Pos,
        structure: &Structure,
        rotation: StructureRotation,
        entities: bool,
    ) {
        let size = rotation.size(structure.size);
        self.remove_barriers(world, pos, size);
        let space: Vec<Pos> = around(pos, size, false).collect();
        // Quietly, so that nothing of the last run drops.
        self.set_blocks_to(world, &space, "minecraft:air", false);
        let low = [0, 1, 2].map(|i| pos[i] + OFFSET[i]);
        self.discard_entities(world, low, size);
        // The structure turns about its corner, which moves so that the box stays put.
        let [x, _, z] = structure.size;
        let far = rotation.apply([x - 1, 0, z - 1]);
        let origin = [0, 1, 2].map(|i| pos[i] + OFFSET[i] - far[i].min(0));
        let how = Stamp {
            rotation,
            entities,
            ..Stamp::default()
        };
        self.stamp_structure(world, origin, structure, &how);
    }

    /// Barriers close the structure in: the test has no view of the sky. No test instance
    /// block gives way to them.
    pub(super) fn encase_test(&mut self, world: &str, pos: Pos, size: [i32; 3]) {
        let shell: Vec<Pos> = around(pos, size, true)
            .filter(|p| !inside(pos, size, *p))
            .filter(|p| self.name_of_block(world, *p) != Some("minecraft:test_instance_block"))
            .collect();
        self.set_blocks_to(world, &shell, "minecraft:barrier", true);
    }
}
