//! `vanilla:anvil`: a world that Orewyn saves comes back after a restart, and a world that vanilla
//! made opens with no generator.

use crate::common;
use crate::common::clock::count_ticks;

mod compression;
mod linked_folders;

use std::path::Path;
use std::sync::Arc;

use crate::common::building::joined;
use orewyn::config::Config;
use orewyn::instance::{Instance, WorldProviders};
use orewyn::storage::anvil::{Compression, WorldFolder};
use orewyn::wire::{Nbt, NbtCompound, encode_to_vec};

pub(crate) async fn start(world: &Path, generator: Option<Arc<common::flat::Flat>>) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let gen_line = if generator.is_some() {
        "generator = \"test:flat\"\n"
    } else {
        ""
    };
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\n{gen_line}storage = \"vanilla:anvil\"\npath = {:?}\n",
        world.display()
    );
    let config = Config::from_toml(&text).expect("test config");
    let mut providers = WorldProviders::default();
    if let Some(g) = generator {
        providers = providers.generator("test:flat", g);
    }
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts")
}

#[tokio::test]
async fn saved_chunks_come_back_after_a_restart_and_the_generator_is_not_asked() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let flat = common::flat::flat();
    let instance = start(&world, Some(Arc::clone(&flat))).await;
    let client = joined(&instance, "Steve").await;
    drop(client);
    instance.shutdown().await;
    assert!(
        world.join("level.dat").exists(),
        "the seed and spawn are kept"
    );
    assert!(
        world
            .join("dimensions/minecraft/overworld/region/r.0.0.mca")
            .exists(),
        "the chunks are saved at shutdown"
    );

    // A generator that gives other blocks: what the client sees must still be what was saved.
    let other = Arc::new(common::flat::Flat {
        bedrock: flat.stone,
        stone: flat.bedrock,
        glowstone: flat.glowstone,
    });
    let instance = start(&world, Some(other)).await;
    let client = joined(&instance, "Steve").await;
    let reg = common::flat::registry();
    let id = |n: &str| reg.state_id(n, &[]);
    assert_eq!(client.block_at(5, -64, 5), id("minecraft:bedrock"));
    assert_eq!(client.block_at(5, 0, 5), id("minecraft:stone"));
    instance.shutdown().await;
}

/// Makes the stored chunk (x, 0) what vanilla's `--forceUpgrade` leaves of a chunk from before
/// 1.18 (no `yPos`), or what vanilla leaves of one it then loaded only as a neighbour.
fn half_upgrade(world: &Path, x: i32, status: &str, y_pos: bool) {
    let regions = WorldFolder::new(world)
        .dimension("minecraft:overworld", false)
        .unwrap();
    let mut nbt = regions.read_nbt(x, 0).unwrap().expect("a saved chunk");
    let retrogen = NbtCompound::new()
        .with("has_below_zero_retrogen", Nbt::Byte(1))
        .with("target_status", Nbt::String("minecraft:spawn".into()));
    nbt.insert("status", Nbt::String(status.into()));
    nbt.insert("retrogen", Nbt::Compound(retrogen));
    if !y_pos {
        nbt.remove("yPos");
    }
    let mut bytes = encode_to_vec(&nbt);
    // A stored root has a name, here the empty one.
    bytes.splice(1..1, [0, 0]);
    regions
        .write_chunk(x, 0, &bytes, Compression::Zlib, 0)
        .unwrap();
}

#[tokio::test]
async fn a_world_that_force_upgrade_left_half_done_shows_its_blocks() {
    common::logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let world = dir.path().join("world");
    let flat = common::flat::flat();
    let instance = start(&world, Some(Arc::clone(&flat))).await;
    drop(joined(&instance, "Steve").await);
    instance.shutdown().await;
    half_upgrade(&world, 0, "minecraft:empty", false);
    half_upgrade(&world, 1, "minecraft:structure_starts", true);

    // A generator that gives other blocks: it must not run over what is stored.
    let other = Arc::new(common::flat::Flat {
        bedrock: flat.stone,
        stone: flat.bedrock,
        glowstone: flat.glowstone,
    });
    let instance = start(&world, Some(other)).await;
    let client = joined(&instance, "Steve").await;
    let reg = common::flat::registry();
    let id = |n: &str| reg.state_id(n, &[]);
    for x in [5, 21] {
        let seen = [client.block_at(x, -64, 5), client.block_at(x, 0, 5)];
        let kept = [id("minecraft:bedrock"), id("minecraft:stone")];
        assert_eq!(seen, kept, "x {x}: {:#?}", common::logs::lines());
    }
    instance.shutdown().await;
}
