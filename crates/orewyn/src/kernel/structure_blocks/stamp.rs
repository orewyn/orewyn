//! Places a structure in the world.

use orewyn_shared::world::behaviour::{Pos, StructureMirror, StructureRotation};

use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;
use crate::model::Structure;

/// How a structure is placed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stamp {
    pub(crate) mirror: StructureMirror,
    pub(crate) rotation: StructureRotation,
    /// The share of the blocks that is placed.
    pub(crate) integrity: f32,
    pub(crate) seed: i64,
    /// The blocks do not hear of each other, so they keep the shapes that were saved.
    pub(crate) strict: bool,
}

impl Default for Stamp {
    fn default() -> Self {
        Self {
            mirror: StructureMirror::None,
            rotation: StructureRotation::None,
            integrity: 1.0,
            seed: 0,
            strict: false,
        }
    }
}

impl State {
    /// Places `structure` with its corner at `origin`, flipped and turned around it.
    pub(crate) fn stamp_structure(
        &mut self,
        world: &str,
        origin: Pos,
        structure: &Structure,
        how: &Stamp,
    ) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(registry) = chunks.registry() else {
            return;
        };
        let providers = &chunks.providers.blocks;
        let kept = match providers.first() {
            Some(rules) if how.integrity < 1.0 => {
                rules.kept(structure.blocks.len(), how.integrity, how.seed)
            }
            _ => vec![true; structure.blocks.len()],
        };
        let mut blocks = Vec::new();
        let mut entities = Vec::new();
        for (block, _) in structure.blocks.iter().zip(kept).filter(|(_, kept)| *kept) {
            let turned = how.rotation.apply(how.mirror.apply(block.pos));
            let at = [0, 1, 2].map(|i| origin[i] + turned[i]);
            let pairs: Vec<(&str, &str)> = block
                .properties
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            // A block or property that this version lacks leaves air.
            let Some(state) = registry.state_id_or_default(&block.name, &pairs) else {
                continue;
            };
            let rules = providers.iter().find(|r| r.claims(&block.name));
            let state = rules.map_or(state, |r| r.turned(state, how.mirror, how.rotation));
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
        if how.strict {
            return;
        }
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        if let Some(chunks) = self.chunks.get_mut(world) {
            let mut editor = Editor::new(chunks, changed);
            for (at, state) in blocks {
                editor.tell_neighbours(at, state);
            }
        }
    }
}
