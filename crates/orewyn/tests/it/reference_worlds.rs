//! A test client against the chunks that the vanilla server recorded, in all three dimensions.
//!
//! An instance that serves the recorded world shows the client the recorded blocks, biomes and
//! the light that vanilla computes for them, which `vanilla:lighting` computes here because the
//! copy of the world has none. What a generator makes is checked where it lives, in fallow.

#![allow(clippy::cast_possible_truncation, reason = "tests fail loudly")]

use crate::common::clock::count_ticks;
use std::path::Path;

use crate::common::reference::{Differences, Reference, differences, find};
use crate::common::worlds::join;
use orewyn::config::Config;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Joined, TestClient};
use orewyn_shared::world::DimensionType;

/// An instance with the recorded seed and one world of the dimension type, and a client that
/// holds the chunks around the recorded spawn.
async fn start(
    reference: &Reference,
    dimension_type: &str,
    path: &Path,
) -> (Instance, TestClient, Joined) {
    let generator = "orewyn:flat";
    // Vanilla finds a spawn only in the overworld. The recordings of the other dimensions are
    // around the same chunk, so the player is put there.
    let spawn = if dimension_type == DimensionType::OVERWORLD {
        String::new()
    } else {
        let (x, _, z) = reference.spawn();
        format!("spawn = [{x}, 100.0, {z}]\n")
    };
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let text = format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n\
         [tick]\nrandom-tick-speed = 0\n\
         [worlds]\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\ntype = \"{dimension_type}\"\nseed = \"{}\"\n\
         generator = \"{generator}\"\nstructures = false\n\
         storage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\npath = {:?}\n{spawn}",
        reference.seed,
        path.display(),
    );
    let config = Config::from_toml(&text).expect("test config");
    let instance = Instance::start(&config)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let (mut client, joined) = join(&instance, "Steve").await;
    crate::common::dimensions::chunks(&mut client).await;
    (instance, client, joined)
}

/// The differences of every chunk that the client holds.
fn compare(client: &TestClient, reference: &Reference) -> Differences {
    let mut total = Differences::default();
    for (x, z) in client.chunk_positions() {
        differences(client, &reference.chunk(x, z), &mut total);
    }
    total
}

async fn serves_the_recorded_world(dimension_type: &'static str) {
    // One seed shows the path from storage to the client; the light parity check compares
    // every chunk of every seed.
    let Some(reference) = find(dimension_type, "light").into_iter().next() else {
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let (x, _, z) = reference.spawn();
    let chunk = ((x.floor() as i32) >> 4, (z.floor() as i32) >> 4);
    // The view, and the ring around it that lighting reads.
    reference.copy_unlit(dir.path(), chunk, 4);
    let (instance, client, joined) = start(&reference, dimension_type, dir.path()).await;
    if dimension_type == DimensionType::OVERWORLD {
        assert_eq!(joined.position, reference.spawn());
    }
    assert_eq!(compare(&client, &reference), Differences::default());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_sees_a_recorded_overworld_with_vanillas_light() {
    serves_the_recorded_world(DimensionType::OVERWORLD).await;
}

#[tokio::test]
async fn a_client_sees_a_recorded_nether_with_vanillas_light() {
    serves_the_recorded_world(DimensionType::THE_NETHER).await;
}

#[tokio::test]
async fn a_client_sees_a_recorded_end_with_vanillas_light() {
    serves_the_recorded_world(DimensionType::THE_END).await;
}
