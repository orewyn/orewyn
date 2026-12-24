//! The vanilla overworld, Anvil storage and vanilla light, linked into the server: a client that
//! joins sees the terrain, biomes and light that the generator makes for the seed.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "tests fail loudly; the offsets are 0 to 15"
)]

use crate::common;

use std::sync::Arc;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{LoginOutcome, TestClient};
use orewyn::vanilla::worldgen::provider::VanillaOverworld;
use orewyn_shared::world::provider::{WorldCtx, WorldGenerator};
use orewyn_shared::world::{Chunk, ChunkPos, Dimension, Formats, Status, Strategy};

const SEED: i64 = 1;

fn config(world: &std::path::Path) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\nseed = \"{SEED}\"\ngenerator = \"vanilla:overworld\"\n\
         storage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\npath = {:?}\n",
        world.display()
    );
    Config::from_toml(&text).expect("test config")
}

/// The chunk that the generator makes alone, for the same registries as the instance.
fn expected(x: i32, z: i32) -> Chunk {
    let dir = common::vanilla::dir();
    let blocks = Arc::new(common::flat::registry());
    let biomes = common::vanilla::biomes();
    let formats = Formats {
        blocks: Strategy::Blocks {
            global_bits: blocks.global_bits(),
        },
        biomes: Strategy::Biomes {
            global_bits: biomes.global_bits(),
        },
    };
    let empty = Chunk::empty(ChunkPos { x, z }, Dimension::OVERWORLD, formats, 0, 0);
    let world = WorldCtx {
        world: "orewyn:world".to_owned(),
        seed: SEED,
        structures: true,
        preset: orewyn_shared::world::Preset::Normal,
    };
    VanillaOverworld::new(dir, blocks, biomes)
        .generate(&world, empty, Status::Features, &[])
        .unwrap()
}

#[tokio::test]
async fn a_client_sees_the_terrain_biomes_and_light_of_the_seed() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let instance = Instance::start(&config(&dir.path().join("world")))
        .await
        .expect("instance starts");
    let mut client = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(matches!(
        client.login("Steve", |_, _| {}).await.unwrap(),
        LoginOutcome::Finished(_)
    ));
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    assert!(
        client
            .wait_for_chunks(25, Duration::from_mins(2))
            .await
            .unwrap(),
        "{:#?}",
        common::logs::lines()
    );
    let (cx, cz) = client.view_center().expect("a view centre");
    let want = expected(cx, cz);
    let (x0, z0) = (cx * 16, cz * 16);
    let mut checked = 0;
    for (dx, dz) in [(0_usize, 0_usize), (5, 9), (15, 15), (8, 2)] {
        for y in (-64..320).step_by(7) {
            let (x, z) = (x0 + dx as i32, z0 + dz as i32);
            assert_eq!(client.block_at(x, y, z), want.block(x, y, z), "{x} {y} {z}");
            assert_eq!(client.biome_at(x, y, z), want.biome(x, y, z), "{x} {y} {z}");
            checked += 1;
        }
        let top = i32::from(
            want.heightmaps
                .get(orewyn_shared::world::HeightmapKind::WorldSurface, dx, dz)
                .unwrap(),
        ) - 64;
        let sky = |y| client.light_at(true, x0 + dx as i32, y, z0 + dz as i32);
        assert_eq!(sky(319), Some(15), "open sky above the column");
        assert!(
            sky(top.min(318) - 12).unwrap() < 15,
            "light falls off under the ground"
        );
    }
    assert!(checked > 200);
    drop(client);
    instance.shutdown().await;
}
