//! Reading and changing the properties of the blocks that players rest at.

use orewyn_shared::world::behaviour::{BlockView as _, Pos, Side};

use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;

impl State {
    /// The name of the block at a position, if its chunk is loaded.
    pub(super) fn name_of_block(&self, world: &str, pos: Pos) -> Option<&str> {
        let chunks = self.chunks.get(world)?;
        chunks.registry()?.block_name(chunks.state(pos)?)
    }

    /// Whether the block at `pos` is a bed.
    pub(super) fn is_bed(&self, world: &str, pos: Pos) -> bool {
        self.name_of_block(world, pos)
            .is_some_and(|name| name.ends_with("_bed"))
    }

    pub(super) fn property_at(&self, world: &str, pos: Pos, property: &str) -> Option<String> {
        let chunks = self.chunks.get(world)?;
        let state = chunks.registry()?.state(chunks.state(pos)?)?;
        let found = state.pairs().find(|p| p.0 == property)?;
        Some(found.1.to_owned())
    }

    pub(super) fn facing_at(&self, world: &str, pos: Pos) -> Option<Side> {
        Some(match self.property_at(world, pos, "facing")?.as_str() {
            "north" => Side::North,
            "south" => Side::South,
            "west" => Side::West,
            "east" => Side::East,
            _ => return None,
        })
    }

    /// Changes one property of the block at `pos`, without its neighbours reacting.
    pub(super) fn set_property(&mut self, world: &str, pos: Pos, property: &str, value: &str) {
        let Some(state) = self.chunks.get(world).and_then(|c| {
            let registry = c.registry()?;
            let old = c.state(pos)?;
            let mut pairs: Vec<(&str, &str)> = registry.state(old)?.pairs().collect();
            for pair in &mut pairs {
                if pair.0 == property {
                    pair.1 = value;
                }
            }
            registry.state_id(registry.block_name(old)?, &pairs)
        }) else {
            return;
        };
        self.put_state(world, pos, state);
    }

    pub(super) fn remove_block(&mut self, world: &str, pos: Pos) {
        if let Some(air) = self
            .chunks
            .get(world)
            .map(crate::kernel::chunks::WorldChunks::air)
        {
            self.put_state(world, pos, air);
        }
    }

    fn put_state(&mut self, world: &str, pos: Pos, state: u32) {
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        Editor::new(chunks, changed).set(pos, state, false);
    }
}
