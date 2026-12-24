//! A save that vanilla wrote: its overworld and its Nether open from the same `path`, with no
//! generator. The save is put together from the recordings of one seed
//! (`cargo xtask reference-chunks --set terrain`, with and without `--dimension nether`);
//! without them the test says so and passes.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;
use crate::recordings;

use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::time::Duration;

use common::vanilla;
use common::worlds::join;
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::storage::anvil::{ChunkCodec, Registries, WorldFolder};
use orewyn_shared::world::{Chunk, Dimension};

const SEED: &str = "12345";

/// One dimension of the save: the world that opens it and where its recording is.
struct Recorded {
    world: &'static str,
    dimension_type: &'static str,
    folder: &'static str,
    extent: Dimension,
}

const DIMENSIONS: [Recorded; 2] = [
    Recorded {
        world: "orewyn:world",
        dimension_type: "minecraft:overworld",
        folder: "reference/terrain",
        extent: Dimension::OVERWORLD,
    },
    Recorded {
        world: "orewyn:world_nether",
        dimension_type: "minecraft:the_nether",
        folder: "reference/the_nether/terrain",
        extent: Dimension::NETHER,
    },
];

impl Recorded {
    fn recording(&self) -> PathBuf {
        vanilla::dir().join(self.folder).join(SEED)
    }

    /// The chunk of the world spawn, from the recorder's manifest.
    fn spawn_chunk(&self) -> (i32, i32) {
        let text = std::fs::read_to_string(self.recording().join("manifest.json")).unwrap();
        let manifest: serde_json::Value = serde_json::from_str(&text).unwrap();
        let at = |i: usize| i32::try_from(manifest["spawn_chunk"][i].as_i64().unwrap()).unwrap();
        (at(0), at(1))
    }

    /// Copies the region files that hold the view around the spawn chunk into `save`.
    fn copy_into(&self, save: &Path) {
        let (cx, cz) = self.spawn_chunk();
        let from = WorldFolder::new(self.recording());
        let to = WorldFolder::new(save);
        let dir = |w: &WorldFolder| w.dimension_dir(self.dimension_type).unwrap().join("region");
        std::fs::create_dir_all(dir(&to)).unwrap();
        for x in [cx - 2, cx + 2] {
            for z in [cz - 2, cz + 2] {
                let name = format!("r.{}.{}.mca", x >> 5, z >> 5);
                std::fs::copy(dir(&from).join(&name), dir(&to).join(&name)).unwrap();
            }
        }
    }

    /// The chunk as vanilla saved it.
    fn chunk(&self, save: &Path, x: i32, z: i32) -> Chunk {
        let dir = vanilla::dir();
        let version: serde_json::Value =
            serde_json::from_str(&std::fs::read_to_string(dir.join("version.json")).unwrap())
                .unwrap();
        let codec = ChunkCodec {
            registries: Registries {
                blocks: common::flat::registry(),
                biomes: vanilla::biomes(),
            },
            dimension: self.extent,
            data_version: i32::try_from(version["world_version"].as_i64().unwrap()).unwrap(),
        };
        let mut regions = WorldFolder::new(save)
            .dimension(self.dimension_type, false)
            .unwrap();
        codec
            .decode(&regions.read_nbt(x, z).unwrap().unwrap())
            .unwrap()
    }

    /// Both worlds of the save, with this one as the default.
    fn config(&self, save: &Path) -> Config {
        let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
        let mut text = format!(
            "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
             [worlds]\nview-distance = 2\ndefault = \"{}\"\n",
            self.world
        );
        for d in &DIMENSIONS {
            let (cx, cz) = d.spawn_chunk();
            let _ = write!(
                text,
                "[worlds.\"{}\"]\ntype = \"{}\"\nstorage = \"vanilla:anvil\"\n\
                 path = {:?}\nspawn = [{}.5, 128.0, {}.5]\n",
                d.world,
                d.dimension_type,
                save.display(),
                cx * 16 + 8,
                cz * 16 + 8,
            );
        }
        Config::from_toml(&text).expect("test config")
    }
}

#[tokio::test]
async fn the_overworld_and_the_nether_of_a_vanilla_save_open_from_one_path() {
    if DIMENSIONS.iter().any(|d| !d.recording().is_dir()) {
        recordings::skip(&format!(
            "no reference chunks of seed {SEED} for both dimensions (run `cargo xtask reference-chunks --accept-eula --set terrain`, with and without `--dimension nether`)"
        ));
        return;
    }
    let save = tempfile::tempdir().unwrap();
    // The seed and the version of the save are the same in both recordings.
    let first = WorldFolder::new(DIMENSIONS[0].recording());
    std::fs::copy(first.level_dat(), save.path().join("level.dat")).unwrap();
    for d in &DIMENSIONS {
        d.copy_into(save.path());
    }
    for d in &DIMENSIONS {
        let (cx, cz) = d.spawn_chunk();
        let want = d.chunk(save.path(), cx, cz);
        let instance = Instance::start(&d.config(save.path()))
            .await
            .expect("instance starts");
        // A name of its own for each instance: a saved player returns to the world it left.
        let name = if d.folder.contains("nether") {
            "Bea"
        } else {
            "Ann"
        };
        let (mut client, joined) = join(&instance, name).await;
        assert_eq!(joined.dimension, d.world);
        assert!(
            client
                .wait_for_chunks(25, Duration::from_mins(1))
                .await
                .unwrap()
        );
        assert_eq!(client.dimension_type(), d.dimension_type);
        for (dx, dz) in [(0, 0), (5, 9), (15, 15), (8, 2)] {
            for y in (d.extent.min_y..d.extent.min_y + d.extent.height).step_by(3) {
                let (x, z) = (cx * 16 + dx, cz * 16 + dz);
                assert_eq!(client.block_at(x, y, z), want.block(x, y, z), "{x} {y} {z}");
                let slot = usize::try_from((y - d.extent.min_y) / 16 + 1).unwrap();
                let [lx, ly, lz] = [x, y, z].map(|v| usize::try_from(v.rem_euclid(16)).unwrap());
                let light = want.light.block[slot].get(lx, ly, lz);
                assert_eq!(client.light_at(false, x, y, z), light, "{x} {y} {z}");
            }
        }
        drop(client);
        instance.shutdown().await;
    }
}
