//! `orewyn:flat`: the flat world of the core, the same layers and biome in every chunk
//! ([ADR-0556](../../../docs/adr/ADR-0556-the-core-has-a-flat-generator.md)).

use std::sync::Arc;

use orewyn_shared::world::preset::Flat;
use orewyn_shared::world::provider::{NeighbourRef, WorldCtx, WorldGenerator};
use orewyn_shared::world::{
    BiomeRegistry, BlockPos, BlockRegistry, Chunk, DimensionType, PalettedContainer, Preset,
    Status, StatusPlan,
};

/// The generator. What it makes is the `flat` preset of the world ([`WorldCtx::preset`]):
/// only its layers and its biome, without the decoration of vanilla.
#[derive(Debug)]
pub struct FlatGenerator {
    blocks: Arc<BlockRegistry>,
    biomes: BiomeRegistry,
}

/// What the preset of a world means in this instance.
struct Plan {
    /// The block states from the bottom of the dimension up.
    layers: Vec<u32>,
    biome: u32,
}

impl FlatGenerator {
    /// The generator over the block and biome registries of the instance.
    #[must_use]
    pub fn new(blocks: Arc<BlockRegistry>, biomes: BiomeRegistry) -> Self {
        Self { blocks, biomes }
    }

    fn plan_of(&self, preset: &Preset) -> Result<Plan, String> {
        match preset {
            Preset::Flat(flat) => self.resolve(flat),
            // A temporary or saved world has no preset of its own: the default layers.
            Preset::Normal => self.resolve(&Flat::default()),
            _ => Err("orewyn:flat makes flat worlds only".to_owned()),
        }
    }

    fn resolve(&self, flat: &Flat) -> Result<Plan, String> {
        let mut layers = Vec::new();
        for layer in &flat.layers {
            let state = self
                .blocks
                .state_id_or_default(&layer.block, &[])
                .ok_or_else(|| format!("orewyn:flat: unknown block `{}`", layer.block))?;
            let height = usize::try_from(layer.height).unwrap_or(usize::MAX);
            layers.extend(std::iter::repeat_n(state, height));
        }
        let biome = self
            .biomes
            .id(&flat.biome)
            .ok_or_else(|| format!("orewyn:flat: unknown biome `{}`", flat.biome))?;
        Ok(Plan { layers, biome })
    }
}

impl WorldGenerator for FlatGenerator {
    fn dimension_types(&self, world: &WorldCtx) -> Result<Vec<String>, String> {
        self.plan_of(&world.preset)?;
        Ok([
            DimensionType::OVERWORLD,
            DimensionType::THE_NETHER,
            DimensionType::THE_END,
        ]
        .map(str::to_owned)
        .into())
    }

    fn plan(&self, _: &WorldCtx) -> StatusPlan {
        StatusPlan::single(Status::Features)
    }

    fn generate(
        &self,
        world: &WorldCtx,
        mut chunk: Chunk,
        status: Status,
        _: &[NeighbourRef<'_>],
    ) -> Result<Chunk, String> {
        let plan = self.plan_of(&world.preset)?;
        for section in &mut chunk.sections {
            section.biomes = PalettedContainer::filled(section.biomes.strategy(), plan.biome);
        }
        let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
        let filled = (chunk.dimension.min_y..).zip(&plan.layers);
        for (y, &state) in filled.filter(|(_, state)| !self.blocks.is_air(**state)) {
            for z in 0..16 {
                for x in 0..16 {
                    chunk.set_block(x0 + x, y, z0 + z, state);
                }
            }
        }
        chunk.prime_heightmaps(&self.blocks);
        chunk.status = status;
        Ok(chunk)
    }

    fn spawn(&self, world: &WorldCtx) -> Option<BlockPos> {
        // ponytail: the bottom of the three dimension types of vanilla. Upgrade path: ask with
        // the dimension type of the world, when a data pack can change it.
        let bottom = if world.dimension == DimensionType::OVERWORLD {
            -64
        } else {
            0
        };
        let height = self.plan_of(&world.preset).ok()?.layers.len();
        Some(BlockPos::new(0, bottom + i32::try_from(height).ok()?, 0))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use orewyn_shared::world::{ChunkPos, Dimension, Formats, Strategy};

    use super::*;

    #[test]
    fn a_chunk_has_the_biome_and_no_block_without_layers() {
        let report = r#"{"minecraft:air":{"states":[{"id":0,"default":true}]}}"#;
        let blocks = Arc::new(BlockRegistry::from_report(report).unwrap());
        let biomes = BiomeRegistry::new(vec!["a:one".into(), "a:two".into()]);
        let formats = Formats {
            blocks: Strategy::Blocks { global_bits: 4 },
            biomes: Strategy::Biomes { global_bits: 1 },
        };
        let world = WorldCtx {
            world: "a:world".into(),
            seed: 0,
            structures: false,
            dimension: DimensionType::OVERWORLD.into(),
            preset: Preset::Flat(Box::new(Flat {
                layers: Vec::new(),
                biome: "a:two".into(),
                ..Flat::default()
            })),
        };
        let empty = Chunk::empty(
            ChunkPos { x: 1, z: -1 },
            Dimension::OVERWORLD,
            formats,
            0,
            0,
        );
        let made = FlatGenerator::new(blocks, biomes)
            .generate(&world, empty, Status::Features, &[])
            .unwrap();
        // The first block and the last one of the section.
        assert_eq!(made.biome(16, -64, -16), Some(1));
        assert_eq!(made.biome(31, -49, -1), Some(1));
        assert_eq!(made.block(16, -64, -16), Some(0));
        assert_eq!(made.status, Status::Features);
    }

    #[test]
    fn a_world_without_a_preset_gets_the_default_layers() {
        let report = r#"{"minecraft:air":{"states":[{"id":0,"default":true}]},
            "minecraft:bedrock":{"states":[{"id":1,"default":true}]},
            "minecraft:dirt":{"states":[{"id":2,"default":true}]},
            "minecraft:grass_block":{"states":[{"id":3,"default":true}]}}"#;
        let blocks = Arc::new(BlockRegistry::from_report(report).unwrap());
        let biomes = BiomeRegistry::new(vec!["minecraft:plains".into()]);
        let plan = FlatGenerator::new(blocks, biomes).plan_of(&Preset::Normal);
        assert_eq!(plan.unwrap().layers, [1, 2, 2, 3]);
    }
}
