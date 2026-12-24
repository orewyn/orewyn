//! The template of a scenario that sets `instance.template-chunks`: a square of flat chunks,
//! written as an Anvil world into the run folder.

use std::path::Path;
use std::sync::Arc;

use orewyn_shared::world::Preset;
use orewyn_shared::world::provider::WorldStorage;
use orewyn_shared::world::{
    BiomeRegistry, BlockRegistry, Chunk, ChunkPos, Dimension, DimensionType, Formats, Status,
    Strategy,
};

use crate::tools::bench::error::BenchError;

/// The y of the top block of the ground.
const GROUND: i32 = 63;

fn read(path: &Path) -> Result<String, BenchError> {
    std::fs::read_to_string(path).map_err(|e| {
        BenchError::Instance(format!(
            "{}: {e} (run `cargo xtask extract-data` first)",
            path.display()
        ))
    })
}

/// The data folder of the one extracted release.
fn release(data: &Path) -> Result<std::path::PathBuf, BenchError> {
    std::fs::read_dir(data)?
        .filter_map(Result::ok)
        .map(|e| e.path())
        .find(|p| p.join("reports/blocks.json").is_file())
        .ok_or_else(|| {
            BenchError::Instance(format!(
                "no extracted release in {}: run `cargo xtask extract-data`",
                data.display()
            ))
        })
}

/// Writes at least `chunks` chunks, in a square around chunk 0, with stone to y 63 in the lowest
/// 16 blocks below it.
// ponytail: one stone layer in an otherwise empty chunk. Upgrade path: chunks of a real world,
// when the packet size of a copy is to be measured.
pub fn write(data: &Path, at: &Path, chunks: u64) -> Result<(), BenchError> {
    let failed = |e: String| BenchError::Instance(format!("the template: {e}"));
    let release = release(data)?;
    let blocks = BlockRegistry::from_report(&read(&release.join("reports/blocks.json"))?)
        .map_err(|e| failed(e.to_string()))?;
    let info: serde_json::Value = serde_json::from_str(&read(&release.join("version.json"))?)
        .map_err(|e| failed(e.to_string()))?;
    let data_version = info["world_version"]
        .as_i64()
        .and_then(|v| i32::try_from(v).ok())
        .ok_or_else(|| failed("no `world_version`".into()))?;
    let biomes = BiomeRegistry::new(vec!["minecraft:plains".to_owned()]);
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes {
            global_bits: biomes.global_bits(),
        },
    };
    let id = |n: &str| {
        blocks
            .state_id(n, &[])
            .ok_or_else(|| failed(format!("no {n}")))
    };
    let (air, stone) = (id("minecraft:air")?, id("minecraft:stone")?);
    let storage = crate::storage::anvil::AnvilStorage::new(crate::storage::anvil::ChunkCodec {
        registries: crate::storage::anvil::Registries {
            blocks: blocks.clone(),
            biomes,
        },
        dimension: Dimension::OVERWORLD,
        data_version,
    });
    let storage: Arc<dyn WorldStorage> = Arc::new(storage);
    let file = read(&release.join("data/minecraft/dimension_type/overworld.json"))?;
    let overworld = DimensionType::from_json(DimensionType::OVERWORLD, &file).map_err(failed)?;
    storage
        .open("template", &at.display().to_string(), &overworld)
        .map_err(failed)?;
    let all: Vec<Chunk> = square(chunks)
        .into_iter()
        .map(|pos| {
            let mut c = Chunk::empty(pos, Dimension::OVERWORLD, formats, air, 0);
            for y in GROUND - 15..=GROUND {
                for z in 0..16 {
                    for x in 0..16 {
                        c.set_block(pos.x * 16 + x, y, pos.z * 16 + z, stone);
                    }
                }
            }
            c.status = Status::Full;
            c
        })
        .collect();
    storage.save("template", &all).map_err(failed)?;
    storage
        .world_ready("template", 0, Some((0, GROUND + 1, 0)), &Preset::default())
        .map_err(failed)?;
    storage.close("template").map_err(failed)
}

/// The smallest square of chunks around chunk 0 that holds `n`.
fn square(n: u64) -> Vec<ChunkPos> {
    let root = n.isqrt();
    let side = i32::try_from(if root * root < n { root + 1 } else { root }).unwrap_or(0);
    let low = -side / 2;
    (low..low + side)
        .flat_map(|z| (low..low + side).map(move |x| ChunkPos { x, z }))
        .collect()
}
