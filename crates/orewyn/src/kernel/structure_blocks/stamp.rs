//! Places a structure in the world.

use std::collections::BTreeSet;

use orewyn_shared::world::Compound;
use orewyn_shared::world::behaviour::{
    BlockView, Built, Flags, Pos, Side, StructureMirror, StructureRotation,
};

use crate::kernel::blocks::write::Editor;
use crate::kernel::tick::State;
use crate::model::{Structure, StructureEntity};

/// How a structure is placed.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Stamp {
    pub(crate) mirror: StructureMirror,
    pub(crate) rotation: StructureRotation,
    /// The share of the blocks that is placed.
    pub(crate) integrity: f32,
    pub(crate) seed: i64,
    /// The blocks do not hear of being placed or of each other, so they stay as saved.
    pub(crate) strict: bool,
    /// Whether the entities of the structure are placed too.
    pub(crate) entities: bool,
}

impl Default for Stamp {
    fn default() -> Self {
        Self {
            mirror: StructureMirror::None,
            rotation: StructureRotation::None,
            integrity: 1.0,
            seed: 0,
            strict: false,
            entities: false,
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
            let mut pairs: Vec<(&str, &str)> = block
                .properties
                .iter()
                .map(|(k, v)| (k.as_str(), v.as_str()))
                .collect();
            // A block or property that this version lacks leaves air.
            let Some(mut state) = registry.state_id_or_default(&block.name, &pairs) else {
                continue;
            };
            // As vanilla, a block that can hold water keeps the source it is placed into.
            let old = chunks.state(at);
            let fluid = old.and_then(|old| providers.iter().find_map(|r| r.fluid_of(old)));
            if fluid == Some("minecraft:water") {
                pairs.retain(|p| p.0 != "waterlogged");
                pairs.push(("waterlogged", "true"));
                state = registry
                    .state_id_or_default(&block.name, &pairs)
                    .unwrap_or(state);
            }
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
        let flags = if how.strict {
            Flags::STRICT
        } else {
            Flags::QUIET
        };
        self.place_built(world, &blocks, entities, flags);
        if !how.strict {
            self.join_placed(world, &blocks);
        }
        if how.entities {
            self.stamp_entities(world, origin, &structure.entities, how, false);
        }
    }

    /// Writes what the world's providers built: the blocks, which keep their shapes and
    /// hear of nothing as in worldgen, then their block entities and the entities.
    pub(in crate::kernel) fn place_generated(&mut self, world: &str, built: &Built) {
        let Some(format) = self.container_format(world) else {
            return;
        };
        let encoded = |all: &[(Pos, Compound)]| {
            let all = all.iter();
            all.map(|(at, data)| (*at, format.generated_block_entity(data)))
                .collect::<Vec<_>>()
        };
        let entities: Vec<StructureEntity> = encoded(&built.entities)
            .into_iter()
            .map(|(block, nbt)| StructureEntity { block, nbt })
            .collect();
        let block_entities = encoded(&built.block_entities);
        self.place_built(world, &built.blocks, block_entities, Flags::QUIET);
        self.stamp_entities(world, [0; 3], &entities, &Stamp::default(), false);
    }

    /// Writes blocks that were made together, then their block entities.
    pub(in crate::kernel) fn place_built(
        &mut self,
        world: &str,
        blocks: &[(Pos, u32)],
        entities: Vec<(Pos, Vec<u8>)>,
        flags: Flags,
    ) {
        self.write_flagged(world, blocks, flags);
        self.write_block_entities(world, entities);
    }

    /// The placed blocks and those around them take the shapes that fit each other, and
    /// hear that they changed.
    fn join_placed(&mut self, world: &str, blocks: &[(Pos, u32)]) {
        let changed = self.blocks.changed.entry(world.to_owned()).or_default();
        let Some(chunks) = self.chunks.get_mut(world) else {
            return;
        };
        let around: BTreeSet<Pos> = blocks
            .iter()
            .flat_map(|&(at, _)| {
                Side::SHAPE_ORDER
                    .map(|s| s.from(at))
                    .into_iter()
                    .chain([at])
            })
            .collect();
        let mut editor = Editor::new(chunks, changed);
        for at in around {
            if let Some(state) = editor.chunks.state(at) {
                let shaped = editor.shaped_or_air(at, state);
                if shaped != state {
                    editor.set(at, shaped, true);
                }
            }
        }
        for &(at, state) in blocks {
            if editor.chunks.state(at) == Some(state) {
                editor.tell_neighbours(at, state);
            }
        }
    }
}
