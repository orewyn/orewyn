//! Which loaded chunks hold circuit blocks, so that the region map keeps each loaded circuit in
//! one region ([ADR-0281](../../../../docs/adr/ADR-0281-circuit-sections-are-active.md)).

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::{Chunk, ChunkPos};

use super::world::WorldChunks;
use crate::model::Section;

/// The circuit blocks of the `full` chunks of a world, counted as they change.
///
/// `ponytail:` every block that a live block acts on counts, a lone door included, so regions
/// merge more often than signals need. Upgrade path: count only the blocks that pass a signal on.
#[derive(Debug, Default)]
pub(super) struct Circuits {
    /// By state ID; empty in a world with no live blocks.
    states: Vec<bool>,
    /// The number of circuit blocks of each chunk that has one.
    chunks: BTreeMap<ChunkPos, usize>,
    /// Whether the set of chunks changed since [`WorldChunks::changed_circuit_sections`].
    changed: bool,
}

impl Circuits {
    fn holds(&self, state: u32) -> bool {
        usize::try_from(state)
            .ok()
            .and_then(|s| self.states.get(s))
            .is_some_and(|c| *c)
    }

    /// Counts a chunk that reached `full`.
    fn open(&mut self, chunk: &Chunk) {
        if self.states.is_empty() {
            return;
        }
        let count = chunk
            .sections
            .iter()
            .map(|s| s.blocks.count(|v| self.holds(v)))
            .sum::<usize>();
        if count > 0 {
            self.changed |= self.chunks.insert(chunk.pos, count).is_none();
        }
    }

    /// A block of a `full` chunk went from `old` to `new`.
    pub(super) fn swap(&mut self, pos: ChunkPos, old: u32, new: u32) {
        match (self.holds(old), self.holds(new)) {
            (false, true) => {
                let count = self.chunks.entry(pos).or_default();
                self.changed |= *count == 0;
                *count += 1;
            }
            (true, false) => {
                if let Some(count) = self.chunks.get_mut(&pos) {
                    *count = count.saturating_sub(1);
                    if *count == 0 {
                        self.close(pos);
                    }
                }
            }
            _ => {}
        }
    }

    /// Forgets a chunk that left memory.
    pub(super) fn close(&mut self, pos: ChunkPos) {
        self.changed |= self.chunks.remove(&pos).is_some();
    }

    /// Forgets every chunk.
    pub(super) fn clear(&mut self) {
        self.changed |= !self.chunks.is_empty();
        self.chunks.clear();
    }
}

impl WorldChunks {
    /// Looks up which states are circuit blocks: those that a live block acts on.
    pub(super) fn find_circuit_states(&mut self) {
        let states = self
            .registry()
            .map_or(0, orewyn_shared::world::BlockRegistry::state_count);
        let found: Vec<bool> = (0..states)
            .map(|s| {
                let s = u32::try_from(s).unwrap_or(u32::MAX);
                self.behaviour(s)
                    .and_then(|b| b.live())
                    .is_some_and(|l| l.acts(s))
            })
            .collect();
        if found.contains(&true) {
            self.circuits.states = found;
        }
    }

    /// Counts the circuit blocks of a chunk that reached `full`.
    pub(super) fn open_circuits(&mut self, pos: ChunkPos) {
        if let Some(chunk) = self.full(pos) {
            self.circuits.open(&chunk);
        }
    }

    /// The sections that hold a loaded circuit block, if they changed since the last call.
    pub(crate) fn changed_circuit_sections(&mut self) -> Option<BTreeSet<Section>> {
        std::mem::take(&mut self.circuits.changed).then(|| {
            let block = |chunk: i32| f64::from(chunk) * 16.0;
            let mut sections = BTreeSet::new();
            let mut last = None;
            for c in self.circuits.chunks.keys() {
                let section = Section::of_block(block(c.x), block(c.z));
                // Chunks in a row mostly share their section.
                if last.replace(section) != Some(section) {
                    sections.insert(section);
                }
            }
            sections
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_chunk_counts_until_its_last_circuit_block_is_gone() {
        let pos = ChunkPos { x: 1, z: 2 };
        let mut circuits = Circuits {
            states: vec![false, true],
            ..Circuits::default()
        };
        circuits.swap(pos, 0, 1);
        circuits.swap(pos, 0, 1);
        assert!(std::mem::take(&mut circuits.changed), "a chunk got one");
        circuits.swap(pos, 1, 0);
        circuits.swap(pos, 1, 1);
        assert!(!circuits.changed, "it still has one");
        circuits.swap(pos, 1, 0);
        assert!(circuits.changed && circuits.chunks.is_empty());
    }
}
