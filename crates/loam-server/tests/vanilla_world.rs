//! The vanilla overworld, Anvil storage and vanilla light, linked into the server: a client that
//! joins sees the terrain, biomes and light that the generator makes for the seed.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    clippy::cast_possible_wrap,
    reason = "tests fail loudly; the offsets are 0 to 15"
)]

mod common;

use std::sync::Arc;
use std::time::Duration;

use loam_config::Config;
use loam_server::Instance;
use loam_testclient::{LoginOutcome, TestClient};
use loam_vanilla_gen::provider::VanillaOverworld;
use loam_world::provider::{WorldCtx, WorldGenerator};
use loam_world::{BiomeRegistry, Chunk, ChunkPos, Dimension, Formats, Status, Strategy};

const SEED: i64 = 1;

fn config(world: &std::path::Path) -> Config {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"loam:world\"]\nseed = \"{SEED}\"\ngenerator = \"vanilla:overworld\"\n\
         storage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\npath = {:?}\n",
        world.display()
    );
    Config::from_toml(&text).expect("test config")
}

/// The chunk that the generator makes alone, for the same registries as the instance.
fn expected(x: i32, z: i32) -> Chunk {
    let dir = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1"
    ));
    let blocks = Arc::new(common::flat::registry());
    let names = std::fs::read_dir(dir.join("data/minecraft/worldgen/biome"))
        .unwrap()
        .flatten()
        .filter_map(|e| {
            let name = e.file_name().into_string().ok()?;
            Some(format!("minecraft:{}", name.strip_suffix(".json")?))
        })
        .collect();
    let mut names: Vec<String> = names;
    names.sort();
    let biomes = BiomeRegistry::new(names);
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
        world: "loam:world".to_owned(),
        seed: SEED,
        structures: true,
    };
    VanillaOverworld::new(dir, blocks, biomes)
        .generate(&world, empty, Status::Carvers, &[])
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
                .get(loam_world::HeightmapKind::WorldSurface, dx, dz)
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

/// Light for each chunk, on generated terrain, one core:
/// `cargo test --release -p loam-server --test vanilla_world light_cost -- --ignored --nocapture`.
#[test]
#[ignore = "a measurement, not a check"]
fn light_cost() {
    use loam_light::{LightProps, VanillaLighting};
    use loam_world::provider::{Lighting, NeighbourRef};
    let data = std::path::PathBuf::from(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1"
    ));
    let props =
        LightProps::from_report(&std::fs::read_to_string(data.join("reports/light.json")).unwrap())
            .unwrap();
    let light = VanillaLighting::new(Arc::new(props));
    let chunks: Vec<Chunk> = (-2..=2)
        .flat_map(|x| (-2..=2).map(move |z| (x, z)))
        .map(|(x, z)| expected(x, z))
        .collect();
    let world = WorldCtx {
        world: "loam:world".to_owned(),
        seed: SEED,
        structures: true,
    };
    let started = std::time::Instant::now();
    let mut n = 0;
    for c in &chunks {
        let near: Vec<NeighbourRef<'_>> = chunks
            .iter()
            .filter(|o| {
                (o.pos.x - c.pos.x).abs() <= 1 && (o.pos.z - c.pos.z).abs() <= 1 && o.pos != c.pos
            })
            .map(|o| NeighbourRef {
                dx: i8::try_from(o.pos.x - c.pos.x).unwrap(),
                dz: i8::try_from(o.pos.z - c.pos.z).unwrap(),
                chunk: o,
            })
            .collect();
        if near.len() == 8 {
            light.light(&world, c, &near).unwrap();
            n += 1;
        }
    }
    eprintln!(
        "light: {:?} for each chunk ({n} chunks)",
        started.elapsed() / n
    );
}
