//! A new chunk comes with the animals that vanilla places in its biome, when its generator
//! asks for them (ADR-0408).

use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use crate::common;

use common::building::registry_id;
use common::plugins;
use common::worlds::{GENERATED, generated_chunks, join};
use orewyn::tools::testclient::{Other, TestClient};

/// The west and north edges of a chunk of seed 1 where vanilla places sheep in the plains, far
/// from where players join.
const CHUNK: (f64, f64) = (4_160.0, 4_304.0);

#[tokio::test]
async fn a_player_finds_the_animals_of_a_new_chunk() {
    // The test generator gives a world of seed 1 grass, in the plains, and `test:stock`
    // lists sheep there.
    let dir = plugins::packages_of(&["orewyn_test_landmarks", "orewyn_test_stock"]).file(
        "test:stock",
        "config.toml",
        "animals = true\n",
    );
    let config = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\nseed = \"1\"\n\
         game-mode = \"creative\"\nphysics = \"vanilla:physics\"\nmobs = \"test:stock\"\n\
         generator = \"test:landmarks\"\nlighting = \"vanilla:lighting\"\n";
    let instance = plugins::start(&dir, config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    generated_chunks(&mut ann).await;
    instance.command("tp Ann 4160 90 4306");
    let sheep = registry_id("entity_type", "sheep");
    assert!(sees(&mut ann, sheep).await, "{:#?}", common::logs::lines());
    drop(ann);
    instance.shutdown().await;
}

/// Whether the client is told of an entity of `kind` in [`CHUNK`] within [`GENERATED`].
async fn sees(client: &mut TestClient, kind: i32) -> bool {
    let inside = |v: f64, edge: f64| (edge..edge + 16.0).contains(&v);
    let deadline = clock::now() + GENERATED;
    while clock::now() < deadline {
        let seen = client.others_in(Duration::from_millis(500)).await.unwrap();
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
