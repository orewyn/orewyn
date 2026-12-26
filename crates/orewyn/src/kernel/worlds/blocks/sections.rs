//! `host:blocks/read.section`: the states of a whole chunk section, with a version that goes up
//! when its blocks change ([ADR-0575](../../../../../../docs/adr/ADR-0575-a-plugin-reads-a-section-in-one-call.md)).

use std::collections::BTreeMap;

use orewyn_shared::world::{Chunk, ChunkPos, ChunkSection};

use super::super::Worlds;

/// The version of each section of the chunks that plugins read.
#[derive(Debug, Clone, Default)]
pub(crate) struct Versions {
    /// The last version given out. One counter for all sections, so that the version of a
    /// chunk that is loaded again is higher than any that a plugin holds.
    last: u64,
    worlds: BTreeMap<String, imbl::OrdMap<ChunkPos, Vec<u64>>>,
}

impl Versions {
    /// Gives a new version to each section whose blocks differ from the published ones.
    pub(super) fn publish(&mut self, world: &str, old: Option<&Chunk>, new: &Chunk) {
        if !self.worlds.contains_key(world) {
            self.worlds.insert(world.to_owned(), imbl::OrdMap::new());
        }
        let Some(chunks) = self.worlds.get_mut(world) else {
            return;
        };
        let of = chunks.entry(new.pos).or_default();
        of.resize(new.sections.len(), 0);
        for (i, (version, section)) in of.iter_mut().zip(&new.sections).enumerate() {
            let same = old
                .and_then(|c| c.sections.get(i))
                .is_some_and(|s| s.blocks == section.blocks);
            if !same || *version == 0 {
                self.last += 1;
                *version = self.last;
            }
        }
    }

    pub(super) fn forget(&mut self, world: &str, pos: ChunkPos) {
        if let Some(chunks) = self.worlds.get_mut(world) {
            chunks.remove(&pos);
        }
    }

    pub(crate) fn forget_world(&mut self, world: &str) {
        self.worlds.remove(world);
    }

    fn of(&self, world: &str, pos: ChunkPos, section: usize) -> u64 {
        let found = self.worlds.get(world).and_then(|w| w.get(&pos));
        found.and_then(|v| v.get(section)).copied().unwrap_or(0)
    }
}

/// The place in a chunk of the section at height `y`, in sections.
fn index(chunk: &Chunk, y: i32) -> Option<usize> {
    usize::try_from(y.checked_sub(chunk.dimension.min_y >> 4)?).ok()
}

fn answer(version: u64, section: &ChunkSection) -> Vec<u8> {
    let states = section.blocks.values();
    let mut out = Vec::with_capacity(8 + states.len() * 4);
    out.extend_from_slice(&version.to_le_bytes());
    out.extend_from_slice(states.map(u32::to_le_bytes).as_flattened());
    out
}

impl Worlds {
    /// The section at section position `x y z` as `host:blocks/read.section` answers it:
    /// empty when it is still at version `known`.
    #[must_use]
    pub fn section_at(&self, world: &str, [x, y, z]: [i32; 3], known: u64) -> Vec<u8> {
        let pos = ChunkPos { x, z };
        let none = || 0u64.to_le_bytes().to_vec();
        let (Ok(chunks), Ok(versions), Ok(fetched)) = (
            self.chunks.read(),
            self.versions.read(),
            self.fetched.read(),
        ) else {
            return none();
        };
        if let Some(chunk) = chunks.get(world).and_then(|w| w.get(&pos)) {
            let Some(i) = index(chunk, y) else {
                return none();
            };
            return match (chunk.sections.get(i), versions.of(world, pos, i)) {
                (Some(_), version) if version != 0 && version == known => Vec::new(),
                (Some(section), version) => answer(version, section),
                (None, _) => none(),
            };
        }
        // A fetched chunk lives for one tick, so its sections have no version.
        fetched
            .get(world)
            .and_then(|w| w.get(&pos))
            .and_then(|c| c.sections.get(index(c, y)?))
            .map_or_else(none, |section| answer(0, section))
    }
}

#[cfg(test)]
mod tests;
