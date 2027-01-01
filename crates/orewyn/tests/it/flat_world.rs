//! The flat world of the core, `orewyn:flat` (ADR-0556): the world of an instance that
//! configures none.

use crate::common::clock::count_ticks;
use std::path::Path;

use orewyn::instance::{Instance, WorldProviders};
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;

use super::common::building::{self, assert_blocks, dig, place, plain, state};
use super::common::plugins::patient;
use super::common::scene;
use super::common::worlds::{generated_chunks, join};

/// An instance with `extra` as its config, in `dir`, where the default world is stored. Each
/// test is its own process under nextest, so it may change the directory.
async fn start(dir: &Path, extra: &str) -> Instance {
    std::env::set_current_dir(dir).unwrap();
    let line = scene::line();
    let mut config = plain(&format!("{line}gamemode = \"creative\"\n{extra}"));
    patient(&mut config);
    let instance = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    // Players appear on the spawn point, not spread around it.
    scene::gamerule(&instance, "respawn_radius", 0);
    instance
}

/// Joins, and returns the client and the column that the player appears in.
async fn visit(instance: &Instance) -> (TestClient, [i32; 2]) {
    let (mut client, joined) = join(instance, "Ann").await;
    generated_chunks(&mut client).await;
    let (x, _, z) = joined.position;
    #[allow(
        clippy::cast_possible_truncation,
        reason = "a spawn point near the origin"
    )]
    let column = [x.floor() as i32, z.floor() as i32];
    (client, column)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_new_instance_has_a_flat_world_to_build_in() {
    let dir = tempfile::tempdir().unwrap();
    let instance = start(dir.path(), "").await;
    let (mut client, [x, z]) = visit(&instance).await;
    assert_blocks(
        &client,
        &[
            ([x, -64, z], state("bedrock")),
            ([x, -62, z], state("dirt")),
            ([x, -61, z], state("grass_block")),
            ([x, -60, z], state("air")),
        ],
    );
    let dug = [x + 2, -61, z];
    let placed = [x - 2, -60, z];
    dig(&mut client, PlayerActionKind::StartDestroyBlock, dug, 1).await;
    building::passes(&mut client, dug, "air").await;
    place(&mut client, "stone", [x - 2, -61, z], 2).await;
    building::passes(&mut client, placed, "stone").await;
    drop(client);
    instance.shutdown().await;

    let instance = start(dir.path(), "").await;
    let (client, _) = visit(&instance).await;
    assert_blocks(
        &client,
        &[
            (dug, state("air")),
            (placed, state("stone")),
            ([x, -61, z], state("grass_block")),
        ],
    );
    drop(client);
    instance.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_config_names_the_layers() {
    let dir = tempfile::tempdir().unwrap();
    let extra = "[worlds.\"orewyn:world\"]\ngenerator = \"orewyn:flat\"\n\
                 biome = \"minecraft:desert\"\n[worlds.\"orewyn:world\".flat]\n\
                 layers = [\"minecraft:bedrock\", \"2*minecraft:sand\"]\n";
    let instance = start(dir.path(), extra).await;
    let (client, _) = visit(&instance).await;
    assert_blocks(
        &client,
        &[
            ([2, -64, 2], state("bedrock")),
            ([2, -62, 2], state("sand")),
            ([2, -61, 2], state("air")),
        ],
    );
    drop(client);
    instance.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_world_that_names_a_vanilla_generator_does_not_start() {
    let dir = tempfile::tempdir().unwrap();
    std::env::set_current_dir(dir.path()).unwrap();
    let config = plain("[worlds.\"orewyn:world\"]\ngenerator = \"vanilla:overworld\"\n");
    let started = Instance::start_full(&config, Vec::new(), None, &WorldProviders::default())
        .await
        .inspect(count_ticks);
    let why = format!("{:#}", started.err().expect("no start"));
    assert!(why.contains("fallow:world-gen"), "{why}");
}
