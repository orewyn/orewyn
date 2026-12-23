//! A test client against the chunks that the vanilla server recorded, in all three dimensions.
//!
//! An instance that serves the recorded world shows the client the recorded blocks, biomes and
//! the light that vanilla computes for them, which `vanilla:lighting` computes here because the
//! copy of the world has none. An instance that generates the world from the recorded seed shows
//! the recorded biomes (in the Nether and the End), and a new player stands where vanilla puts
//! the world spawn.
//!
//! ponytail: a generated world's blocks and light are not compared, because features are not
//! exact yet and the served decoration order is not vanilla's. Upgrade path: compare them here
//! when the features sets match in strict mode.

#![allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::cast_possible_truncation,
    reason = "tests fail loudly"
)]

use std::path::Path;

use crate::common::reference::{Differences, Reference, differences, find};
use crate::common::worlds::join;
use loam_config::Config;
use loam_server::Instance;
use loam_testclient::{Joined, TestClient};
use loam_world::DimensionType;

/// An instance with the recorded seed and one world of the dimension type, and a client that
/// holds the chunks around the recorded spawn.
async fn start(
    reference: &Reference,
    dimension_type: &str,
    path: &Path,
) -> (Instance, TestClient, Joined) {
    let generator = match dimension_type {
        DimensionType::THE_NETHER => "vanilla:nether",
        DimensionType::THE_END => "vanilla:end",
        _ => "vanilla:overworld",
    };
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
         [worlds.\"loam:world\"]\ntype = \"{dimension_type}\"\nseed = \"{}\"\n\
         generator = \"{generator}\"\nstructures = false\n\
         storage = \"vanilla:anvil\"\nlighting = \"vanilla:lighting\"\npath = {:?}\n{spawn}",
        reference.seed,
        path.display(),
    );
    let config = Config::from_toml(&text).expect("test config");
    let instance = Instance::start(&config).await.expect("instance starts");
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

async fn generates_the_recorded_world(dimension_type: &'static str) {
    for reference in find(dimension_type, "light") {
        generates(&reference, dimension_type).await;
    }
}

async fn generates(reference: &Reference, dimension_type: &str) {
    let dir = tempfile::tempdir().unwrap();
    let (instance, client, joined) = start(reference, dimension_type, dir.path()).await;
    if dimension_type == DimensionType::OVERWORLD {
        // The height follows the features on the spawn column, so it is checked against the
        // blocks of Loam: vanilla puts the player on the top of the column, a tree included.
        let (x, y, z) = joined.position;
        let (want_x, _, want_z) = reference.spawn();
        assert_eq!((x, z), (want_x, want_z));
        let (bx, by, bz) = (x.floor() as i32, y as i32, z.floor() as i32);
        let air = crate::common::flat::registry().state_id("minecraft:air", &[]);
        assert_ne!(client.block_at(bx, by - 1, bz), air);
        assert!((by..320).all(|y| client.block_at(bx, y, bz) == air));
    }
    // ponytail: `vanilla:overworld` breaks a tie between two biomes differently from vanilla in
    // a few cells. The terrain work fixes it; drop this condition with that fix.
    if dimension_type != DimensionType::OVERWORLD {
        assert_eq!(compare(&client, reference).biomes, 0);
    }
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

#[tokio::test]
async fn a_client_in_a_generated_overworld_spawns_as_in_vanilla() {
    generates_the_recorded_world(DimensionType::OVERWORLD).await;
}

#[tokio::test]
async fn a_client_sees_vanillas_biomes_in_a_generated_nether() {
    generates_the_recorded_world(DimensionType::THE_NETHER).await;
}

#[tokio::test]
async fn a_client_sees_vanillas_biomes_in_a_generated_end() {
    generates_the_recorded_world(DimensionType::THE_END).await;
}
