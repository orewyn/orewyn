//! Reading and writing the block entities of the loaded chunks.

use std::sync::Arc;

use orewyn_contracts::BlockHook;
use orewyn_shared::world::behaviour::Pos;
use orewyn_shared::world::{BlockPos, ChunkPos};

use super::entry::Entry;
use super::world::WorldChunks;

impl WorldChunks {
    /// The NBT of the block entity at a position of a full chunk.
    pub(crate) fn block_entity(&self, [x, y, z]: Pos) -> Option<&[u8]> {
        let chunk = self
            .entries
            .get(&ChunkPos::of_block(x, z))?
            .chunk
            .as_ref()?;
        let entity = chunk.block_entities.get(&BlockPos { x, y, z })?;
        Some(&entity.nbt)
    }

    /// The NBT of the block entity of the block that broke at a position: the one that went
    /// with it in this tick, or else the one that is still there.
    pub(crate) fn broken_entity(&self, pos: Pos) -> Option<&[u8]> {
        let [x, y, z] = pos;
        let taken = self.taken.get(&BlockPos { x, y, z });
        taken.map(Vec::as_slice).or_else(|| self.block_entity(pos))
    }

    /// Forgets what broken blocks left behind, at the end of their tick, and says where.
    pub(crate) fn forget_broken_entities(&mut self) -> impl Iterator<Item = Pos> + use<> {
        let taken = std::mem::take(&mut self.taken);
        taken.into_keys().map(|p| [p.x, p.y, p.z])
    }

    /// The block entities of the loaded chunks between the columns of `low` and `high`.
    pub(crate) fn block_entities_between(
        &self,
        low: Pos,
        high: Pos,
    ) -> impl Iterator<Item = (Pos, &[u8])> {
        let [first, last] = [low, high].map(|p| ChunkPos::of_block(p[0], p[2]));
        (first.x..=last.x)
            .flat_map(move |x| (first.z..=last.z).map(move |z| ChunkPos { x, z }))
            .filter_map(|at| self.entries.get(&at)?.chunk.as_ref())
            .flat_map(|chunk| chunk.block_entities.values())
            .map(|e| ([e.pos.x, e.pos.y, e.pos.z], e.nbt.as_slice()))
            .filter(move |(p, _)| [0, 2].iter().all(|&i| (low[i]..=high[i]).contains(&p[i])))
    }

    /// Where the block entities of the full chunks are.
    pub(crate) fn block_entity_positions(&self) -> impl Iterator<Item = Pos> {
        let chunks = self.entries.values().filter_map(|e| e.chunk.as_ref());
        chunks.flat_map(|c| c.block_entities.keys().map(|p| [p.x, p.y, p.z]))
    }

    /// Removes the block entity at a position, so the chunk is saved again.
    pub(crate) fn remove_block_entity(&mut self, [x, y, z]: Pos) {
        let Some(entry) = self.entries.get_mut(&ChunkPos::of_block(x, z)) else {
            return;
        };
        let Some(chunk) = entry.chunk.as_mut() else {
            return;
        };
        let pos = BlockPos { x, y, z };
        if chunk.block_entities.contains_key(&pos) {
            entry.parsed.forget(pos);
            if let Some(gone) = Arc::make_mut(chunk).block_entities.make_mut().remove(&pos) {
                self.taken.insert(pos, gone.nbt);
            }
            entry.version += 1;
            entry.written = true;
        }
    }

    /// Sets the NBT of a block entity, so the chunk is saved again.
    pub(crate) fn set_block_entity(&mut self, [x, y, z]: Pos, nbt: Vec<u8>) {
        let turned = self.turns_page([x, y, z], &nbt);
        let Some(chunk) = self
            .entries
            .get_mut(&ChunkPos::of_block(x, z))
            .and_then(Entry::edit)
        else {
            return;
        };
        let pos = BlockPos { x, y, z };
        let entity = orewyn_shared::world::BlockEntity { pos, nbt };
        chunk.block_entities.make_mut().insert(pos, entity);
        if let Some(state) = turned {
            let claimed = &mut self.ticks.claimed;
            claimed.note(state, BlockHook::PageTurn, [x, y, z], None);
        }
    }
}
