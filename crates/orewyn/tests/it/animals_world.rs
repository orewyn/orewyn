//! A new chunk of the vanilla overworld comes with the animals that vanilla places there
//! (ADR i0682).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use crate::common;

use common::building::{plain, registry_id};
use common::worlds::{GENERATED, generated_chunks, join};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

/// The west and north edges of a chunk of seed 1 where vanilla places pigs, far from where
/// players join. Where each stands depends on the trees, which the recording test compares.
const CHUNK: (f64, f64) = (4_160.0, 4_304.0);

#[tokio::test]
async fn a_player_finds_the_animals_of_a_new_chunk() {
    let config = plain(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nseed = \"1\"\n\
         game-mode = \"creative\"\nphysics = \"vanilla:physics\"\n\
         generator = \"vanilla:overworld\"\nlighting = \"vanilla:lighting\"\n",
    );
    let instance = Instance::start(&config).await.expect("instance starts");
    let (mut ann, _) = join(&instance, "Ann").await;
    generated_chunks(&mut ann).await;
    instance.command("tp Ann 4160 90 4306");
    let pig = registry_id("entity_type", "pig");
    assert!(sees(&mut ann, pig).await, "{:#?}", common::logs::lines());
    drop(ann);
    instance.shutdown().await;
}

/// Whether the client is told of an entity of `kind` in [`CHUNK`] within [`GENERATED`].
async fn sees(client: &mut TestClient, kind: i32) -> bool {
    let inside = |v: f64, edge: f64| (edge..edge + 16.0).contains(&v);
    let deadline = Instant::now() + GENERATED;
    while Instant::now() < deadline {
        let seen = client.others_for(Duration::from_millis(500)).await.unwrap();
        let found = seen.iter().any(|s| match s {
            Other::Spawned {
                position: (x, _, z),
                kind: k,
                ..
            } => *k == kind && inside(*x, CHUNK.0) && inside(*z, CHUNK.1),
            _ => false,
        });
        if found {
            return true;
        }
    }
    false
}
