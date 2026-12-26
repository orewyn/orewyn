//! One dimension of a parity check: its generator, its recorded chunks and how a generated
//! chunk differs from a recorded one.
#![allow(dead_code, reason = "each parity test uses a part of this module")]

use crate::storage::common::recordings;
use orewyn::model::world_storage::WorldStorage;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use orewyn::storage::anvil::{ChunkCodec, Registries};
use orewyn::vanilla::worldgen::{provider::VanillaGenerator, stem::Stem};
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};
mod washed;

use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Formats, Preset, Status, Strategy,
};

pub fn vanilla_dir() -> Option<PathBuf> {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../data/vanilla");
    let mut versions: Vec<_> = std::fs::read_dir(root).ok()?.flatten().collect();
    versions.sort_by_key(std::fs::DirEntry::file_name);
    versions
        .into_iter()
        .map(|e| e.path())
        .find(|p| p.join("reports/blocks.json").exists())
}

pub fn read_json(path: &Path) -> serde_json::Value {
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// One dimension with its generator, its recordings and the codec of its chunks.
pub struct Case {
    pub name: &'static str,
    pub stem: Stem,
    /// `reference/<dimension>`, which holds the `terrain` and `features` sets.
    pub recordings: PathBuf,
    /// The name of the reference set.
    set: String,
    pub codec: ChunkCodec,
    generator: VanillaGenerator,
}

/// The case of one world preset of the overworld, recorded with `--preset <preset>`.
pub fn preset_case(dir: &Path, preset: &str, set: &str) -> Case {
    let mut case = case(dir, Stem::OVERWORLD, set);
    case.recordings = dir
        .join("reference")
        .join(format!("preset_{preset}"))
        .join(set);
    case.set = format!("{set} --preset {preset}");
    case
}

/// The case of one dimension and one reference set (`terrain` or `features`).
pub fn case(dir: &Path, stem: Stem, set: &str) -> Case {
    let name = stem.id.trim_start_matches("vanilla:");
    // The overworld recordings came first and have no folder of their own.
    let folder = if stem.dimension_type == orewyn_shared::world::DimensionType::OVERWORLD {
        ""
    } else {
        stem.dimension_type.trim_start_matches("minecraft:")
    };
    let report = std::fs::read_to_string(dir.join("reports/blocks.json")).unwrap();
    let mut names: Vec<String> = std::fs::read_dir(dir.join("data/minecraft/worldgen/biome"))
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let file = e.file_name();
            let biome = file.to_str()?.strip_suffix(".json")?;
            Some(format!("minecraft:{biome}"))
        })
        .collect();
    names.sort();
    let blocks = BlockRegistry::from_report(&report).unwrap();
    let biomes = BiomeRegistry::new(names);
    let version = read_json(&dir.join("version.json"));
    let generator = VanillaGenerator::for_stem(
        stem,
        dir.to_path_buf(),
        Arc::new(blocks.clone()),
        biomes.clone(),
    );
    Case {
        name,
        stem,
        recordings: dir.join("reference").join(folder).join(set),
        set: set.to_owned(),
        codec: ChunkCodec {
            registries: Registries { blocks, biomes },
            dimension: stem.dimension,
            data_version: i32::try_from(version["world_version"].as_i64().unwrap()).unwrap(),
        },
        generator,
    }
}

impl Case {
    /// The folders of the recorded seeds of this dimension and set, sorted. Without a recording
    /// it says so and returns none, unless `OREWYN_PARITY_REQUIRE` is set, which the full check
    /// does: then it fails with the command that records them.
    pub fn recorded_seeds(&self) -> Vec<PathBuf> {
        let mut seeds: Vec<PathBuf> = std::fs::read_dir(&self.recordings)
            .into_iter()
            .flatten()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.join("manifest.json").exists())
            .collect();
        seeds.sort();
        if seeds.is_empty() {
            self.missing("no recording");
        }
        seeds
    }

    /// Says that the recording of this case cannot be used, and fails if it is required.
    pub fn missing(&self, why: &str) {
        let message = format!(
            "{}: {why}; record it with `cargo xtask reference-chunks --accept-eula --set {} --dimension {}` (add `--quick` for the small set that the commit check samples)",
            self.name, self.set, self.name
        );
        recordings::skip(&message);
    }

    /// A chunk of air in this dimension.
    pub fn empty(&self, x: i32, z: i32) -> Chunk {
        let registries = &self.codec.registries;
        let formats = Formats {
            blocks: Strategy::Blocks {
                global_bits: registries.blocks.global_bits(),
            },
            biomes: Strategy::Biomes {
                global_bits: registries.biomes.global_bits(),
            },
        };
        let air = registries.blocks.state_id("minecraft:air", &[]).unwrap();
        Chunk::empty(ChunkPos { x, z }, self.stem.dimension, formats, air, 0)
    }

    /// Makes the generator blend with the old chunks in `storage`, as the kernel does.
    pub fn blend(&self, seed: i64, storage: Arc<dyn WorldStorage>) {
        self.generator.use_storage(&self.world(seed), storage);
    }

    fn world(&self, seed: i64) -> WorldCtx {
        WorldCtx {
            structures: false,
            dimension: "minecraft:overworld".to_owned(),
            preset: Preset::Normal,
            world: self.name.to_owned(),
            seed,
        }
    }

    pub fn generate(&self, seed: i64, x: i32, z: i32) -> Chunk {
        let chunk = self.empty(x, z);
        let world = self.world(seed);
        self.generator
            .generate(&world, chunk, Status::Carvers, &[])
            .unwrap()
    }

    /// The world spawn that the generator finds under `preset`.
    pub fn spawn(&self, seed: i64, preset: Preset) -> Option<(i32, i32, i32)> {
        self.generator.spawn(&WorldCtx {
            world: self.name.to_owned(),
            seed,
            structures: false,
            dimension: "minecraft:overworld".to_owned(),
            preset,
        })
    }

    pub fn name_of(&self, state: u32) -> &str {
        self.codec.registries.blocks.block_name(state).unwrap()
    }

    /// Whether vanilla's block ticks made the difference: a magma block or soul sand turns the
    /// water above it into a bubble column, cell by cell upwards.
    fn bubbled(
        &self,
        want: &Chunk,
        [x, y, z]: [i32; 3],
        got: &impl Fn([i32; 3]) -> Option<u32>,
        ticked: &[[i32; 3]],
    ) -> bool {
        let below = [x, y - 1, z];
        self.name_of(want.block(x, y, z).unwrap()) == "minecraft:bubble_column"
            && self.name_of(got([x, y, z]).unwrap()) == "minecraft:water"
            && (ticked.contains(&below)
                || got(below).is_some_and(|b| {
                    matches!(
                        self.name_of(b),
                        "minecraft:magma_block" | "minecraft:soul_sand"
                    )
                }))
    }

    /// The blocks of the chunk at `pos` that differ, `got` being the generated state at a
    /// position. Vanilla ticks fluids when it promotes a chunk and for a while after, so a fluid
    /// flows into its surroundings. That is the fluid step, not generation: what the flow did (see
    /// [`washed`]) is counted as spread instead, and so are the bubble columns its block ticks
    /// made.
    pub fn block_differences(
        &self,
        want: &Chunk,
        pos: ChunkPos,
        got: impl Fn([i32; 3]) -> Option<u32>,
    ) -> (Vec<[i32; 3]>, usize) {
        let extent = self.stem.dimension;
        let (x0, z0) = (pos.x * 16, pos.z * 16);
        let mut real = Vec::new();
        for y in extent.min_y..extent.min_y + extent.height {
            for z in z0..z0 + 16 {
                for x in x0..x0 + 16 {
                    if want.block(x, y, z) != got([x, y, z]) {
                        real.push([x, y, z]);
                    }
                }
            }
        }
        let mut spread: Vec<[i32; 3]> = Vec::new();
        loop {
            let (hit, rest): (Vec<_>, Vec<_>) = real.into_iter().partition(|at| {
                self.bubbled(want, *at, &got, &spread) || self.washed(want, pos, *at, &got, &spread)
            });
            real = rest;
            if hit.is_empty() {
                return (real, spread.len());
            }
            spread.extend(hit);
        }
    }

    /// How many biome cells (4 by 4 by 4 blocks) of the chunk differ.
    pub fn biome_differences(&self, want: &Chunk, got: &Chunk) -> usize {
        let extent = self.stem.dimension;
        let (x0, z0) = (got.pos.x * 16, got.pos.z * 16);
        let mut differ = 0;
        for y in (extent.min_y..extent.min_y + extent.height).step_by(4) {
            for z in (z0..z0 + 16).step_by(4) {
                for x in (x0..x0 + 16).step_by(4) {
                    differ += usize::from(want.biome(x, y, z) != got.biome(x, y, z));
                }
            }
        }
        differ
    }
}
