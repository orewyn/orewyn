//! The structure of a test in the world, with the barriers around it.

use orewyn_shared::world::behaviour::Pos;

use crate::kernel::blocks::write::Editor;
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
    pub(super) fn place_test(&mut self, world: &str, pos: Pos, structure: &Structure) {
        self.remove_barriers(world, pos, structure.size);
        let space: Vec<Pos> = around(pos, structure.size, false).collect();
        // Quietly, so that nothing of the last run drops.
        self.set_blocks_to(world, &space, "minecraft:air", false);
        let Some(registry) = self.chunks.get(world).and_then(|c| c.registry()) else {
            return;
        };
        let mut blocks = Vec::new();
        let mut entities = Vec::new();
        for block in &structure.blocks {
            let at = [0, 1, 2].map(|i| pos[i] + OFFSET[i] + block.pos[i]);
            let pairs: Vec<(&str, &str)> = block
                .properties
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            // A block or property that this version lacks leaves air.
            let Some(state) = registry.state_id_or_default(&block.name, &pairs) else {
                continue;
            };
            blocks.push((at, state));
            entities.extend(block.nbt.clone().map(|nbt| (at, nbt)));
        }
        // As vanilla: whole blocks first and block entities last, so that what needs
        // support finds it, and the blocks hear of each other once all stand.
        blocks.sort_by_key(|&(at, state)| {
            let carries = entities.iter().any(|(p, _)| *p == at);
            let chunks = self.chunks.get(world);
            (carries, !chunks.is_some_and(|c| c.conducts(state)))
        });
        self.write_blocks(world, &blocks, false);
        self.write_block_entities(world, entities);
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        if let Some(chunks) = self.chunks.get_mut(world) {
            let mut editor = Editor::new(chunks, changed);
            for (at, state) in blocks {
                editor.tell_neighbours(at, state);
            }
        }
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
