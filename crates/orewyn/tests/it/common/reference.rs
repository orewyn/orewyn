//! The reference chunks that the vanilla server recorded (`cargo xtask reference-chunks`), and
//! how what a test client holds differs from them.

#![allow(
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "test setup fails loudly; each test file uses some helpers; offsets are 0 to 15"
)]

use crate::recordings;
use std::path::{Path, PathBuf};

use orewyn::storage::anvil::{ChunkCodec, Compression, Registries, WorldFolder};
use orewyn::tools::testclient::TestClient;
use orewyn_shared::world::{Chunk, ChunkLight, Dimension};

use super::vanilla;

/// One recorded seed of one set.
pub struct Reference {
    pub dir: PathBuf,
    pub seed: i64,
    codec: ChunkCodec,
    dimension_type: &'static str,
}

/// The recordings of `set` in the dimension type, one for each seed, in seed order. Empty,
/// with a message that names the command which records them, when there are none.
pub fn find(dimension_type: &'static str, set: &str) -> Vec<Reference> {
    let folder = match dimension_type {
        orewyn_shared::world::DimensionType::OVERWORLD => "",
        other => other.trim_start_matches("minecraft:"),
    };
    let data = vanilla::dir();
    let sets = data.join("reference").join(folder).join(set);
    let mut seeds: Vec<i64> = std::fs::read_dir(&sets)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
        .collect();
    seeds.sort_unstable();
    if seeds.is_empty() {
        let name = match folder {
            "" => "overworld",
            other => other.trim_start_matches("the_"),
        };
        let how = format!(
            "no {}: record it with `cargo xtask reference-chunks --accept-eula --set features \
             --dimension {name}` and then `--set light --dimension {name}` (add `--quick` to the \
             first for a small set)",
            sets.display()
        );
        recordings::skip(&how);
    }
    let text = std::fs::read_to_string(data.join("version.json")).unwrap();
    let version: serde_json::Value = serde_json::from_str(&text).unwrap();
    let dimension = Dimension::vanilla(dimension_type);
    let open = |seed: i64| Reference {
        dir: sets.join(seed.to_string()),
        seed,
        codec: ChunkCodec {
            registries: Registries {
                blocks: super::flat::registry(),
                biomes: vanilla::biomes(),
            },
            dimension,
            data_version: i32::try_from(version["world_version"].as_i64().unwrap()).unwrap(),
        },
        dimension_type,
    };
    seeds.into_iter().map(open).collect()
}

impl Reference {
    /// The chunk of the recording, which holds the targets and the chunks around them.
    pub fn chunk(&self, x: i32, z: i32) -> Chunk {
        self.try_chunk(x, z).unwrap()
    }

    /// The chunk of the recording, if it holds one there.
    pub fn try_chunk(&self, x: i32, z: i32) -> Option<Chunk> {
        let mut regions = WorldFolder::new(&self.dir)
            .dimension(self.dimension_type, false)
            .unwrap();
        let nbt = regions.read_nbt(x, z).unwrap()?;
        Some(self.codec.decode(&nbt).unwrap())
    }

    /// The chunks that the recorder compares, as its manifest lists them.
    pub fn targets(&self) -> Vec<(i32, i32)> {
        let text = std::fs::read_to_string(self.dir.join("manifest.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
        serde_json::from_value(manifest["targets"].clone()).unwrap()
    }

    /// Writes a world folder that holds the recorded chunks within `radius` of `center`
    /// without their light and without their scheduled ticks, so that an instance which
    /// serves it lights them itself and changes no block.
    pub fn copy_unlit(&self, into: &Path, (cx, cz): (i32, i32), radius: i32) {
        let from = WorldFolder::new(&self.dir);
        let to = WorldFolder::new(into);
        let mut source = from.dimension(self.dimension_type, false).unwrap();
        let mut target = to.dimension(self.dimension_type, true).unwrap();
        for x in cx - radius..=cx + radius {
            for z in cz - radius..=cz + radius {
                let nbt = source.read_nbt(x, z).unwrap().unwrap();
                let mut chunk = self.codec.decode(&nbt).unwrap();
                chunk.light = ChunkLight::unlit(chunk.sections.len());
                chunk.ticks = orewyn_shared::world::ticks::ChunkTicks::default();
                let mut bytes = Vec::new();
                self.codec
                    .encode(&chunk)
                    .unwrap()
                    .encode_named("", &mut bytes);
                target
                    .write_chunk(x, z, &bytes, Compression::Zlib, 0)
                    .unwrap();
            }
        }
        std::fs::copy(from.level_dat(), to.level_dat()).unwrap();
    }

    /// The position where a player who joins the recorded overworld stands.
    pub fn spawn(&self) -> (f64, f64, f64) {
        let level = WorldFolder::new(&self.dir).read_level_dat().unwrap();
        let pos = level
            .get("Data")
            .and_then(orewyn::protocol::Nbt::as_compound)
            .and_then(|d| d.get("spawn"))
            .and_then(orewyn::protocol::Nbt::as_compound)
            .and_then(|s| s.get("pos"));
        let Some(orewyn::protocol::Nbt::IntArray(p)) = pos else {
            panic!("level.dat has no Data.spawn.pos");
        };
        (
            f64::from(p[0]) + 0.5,
            f64::from(p[1]),
            f64::from(p[2]) + 0.5,
        )
    }
}

/// How many cells of the client's chunks differ from the reference.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Differences {
    pub blocks: usize,
    pub biomes: usize,
    pub sky: usize,
    pub block_light: usize,
}

/// Compares every block, biome and light level of the chunk at `(cx, cz)` of the client with
/// the recorded chunk.
pub fn differences(client: &TestClient, want: &Chunk, out: &mut Differences) {
    let dimension = want.dimension;
    let (x0, z0) = (want.pos.x * 16, want.pos.z * 16);
    for y in dimension.min_y..dimension.min_y + dimension.height {
        for (dx, dz) in (0..16).flat_map(|dz| (0..16).map(move |dx| (dx, dz))) {
            let (x, z) = (x0 + dx, z0 + dz);
            out.blocks += usize::from(client.block_at(x, y, z) != want.block(x, y, z));
            out.biomes += usize::from(client.biome_at(x, y, z) != want.biome(x, y, z));
            let light = |sky| want.light_at(sky, x, y, z);
            if dimension.sky_light {
                out.sky += usize::from(client.light_at(true, x, y, z) != light(true));
            }
            out.block_light += usize::from(client.light_at(false, x, y, z) != light(false));
        }
    }
}
