//! A world with no storage drops the chunks that the generator can make again, and keeps
//! those that changed.

use crate::common;
use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use common::building::{joined, providers, registry_id, state};
use common::plugins;
use common::worlds::{GENERATED, generated_chunks, join};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

/// The chunks of the view square at view distance 4.
const VIEW: u64 = 81;

#[tokio::test]
async fn a_long_flight_leaves_only_the_chunks_around_the_player_and_those_that_changed() {
    let config = common::building::plain(
        "[worlds]\nview-distance = 4\nunload-delay = 10\n[worlds.\"orewyn:world\"]\n\
         game-mode = \"creative\"\ngenerator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n",
    );
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(clock::count_ticks)
        .unwrap();
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 1 63 1 gold_block");
    sees(&mut ann, [1, 63, 1], "gold_block").await;
    let before = resident();
    // 256 chunks in a straight line, 4 at a time.
    for x in (1..=64).map(|step| step * 64) {
        instance.command(&format!("tp Ann {x} 80 0.5"));
        sees(&mut ann, [x + 64, 62, 0], "stone").await;
    }
    let settled = clock::now() + Duration::from_secs(20);
    while instance.kernel_stats().gauges().chunks > 3 * VIEW {
        let held = instance.kernel_stats().gauges().chunks;
        assert!(
            clock::now() < settled,
            "{held} chunks, {} kB",
            resident() - before
        );
        let _ = ann.next_seen(Duration::from_millis(100)).await.unwrap();
    }
    eprintln!(
        "{} chunks, {} kB more than at the start",
        instance.kernel_stats().gauges().chunks,
        resident().saturating_sub(before)
    );
    instance.command("tp Ann 0.5 80 0.5");
    sees(&mut ann, [1, 63, 1], "gold_block").await;
    sees(&mut ann, [1, 62, 1], "stone").await;
    sees(&mut ann, [40, 62, 40], "stone").await;
    assert_eq!(ann.block_at(40, 63, 40), state("air"));
    drop(ann);
    instance.shutdown().await;
}

/// Where vanilla places sheep in the plains of seed 1, far from where players join.
const PASTURE: (f64, f64) = (4_160.0, 4_304.0);

#[tokio::test]
async fn a_chunk_that_came_with_animals_is_not_made_again_with_new_ones() {
    // The test generator gives a world of seed 1 grass, in the plains, and animals.
    let dir = plugins::packages_of(&["orewyn_test_landmarks", "orewyn_test_stock"]).file(
        "test:stock",
        "config.toml",
        "animals = true\n",
    );
    let config = "[worlds]\nview-distance = 2\nunload-delay = 10\n[worlds.\"orewyn:world\"]\n\
         seed = \"1\"\ngame-mode = \"creative\"\nphysics = \"vanilla:physics\"\n\
         mobs = \"test:stock\"\ngenerator = \"test:landmarks\"\nlighting = \"vanilla:lighting\"\n";
    let instance = plugins::start(&dir, config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    generated_chunks(&mut ann).await;
    // Nothing but the animals themselves may change their chunk: no grazing, no grass.
    instance.command("gamerule mob_griefing false");
    instance.command("gamerule random_tick_speed 0");
    instance.command("tp Ann 4160 90 4306");
    assert!(sees_sheep(&mut ann, GENERATED).await);
    instance.command("tp @e[type=!player] 4130 70 4306");
    // Long enough for every mob to be gone from the chunk.
    let after = instance.kernel_stats().ticks() + 40;
    while instance.kernel_stats().ticks() < after {
        let _ = ann.next_seen(Duration::from_millis(50)).await.unwrap();
    }
    instance.command("tp Ann 0.5 90 0.5");
    let after = instance.kernel_stats().ticks() + 60;
    while instance.kernel_stats().ticks() < after {
        let _ = ann.next_seen(Duration::from_millis(50)).await.unwrap();
    }
    instance.command("tp Ann 4160 90 4306");
    assert!(!sees_sheep(&mut ann, Duration::from_secs(5)).await);
    drop(ann);
    instance.shutdown().await;
}

/// Whether the client is told of a sheep in the pasture within `time`.
async fn sees_sheep(client: &mut TestClient, time: Duration) -> bool {
    let sheep = registry_id("entity_type", "sheep");
    let inside = |v: f64, edge: f64| (edge..edge + 16.0).contains(&v);
    let deadline = clock::now() + time;
    while clock::now() < deadline {
        let seen = client.others_in(Duration::from_millis(500)).await.unwrap();
        let found = seen.iter().any(|s| match s {
            Other::Spawned {
                position: (x, _, z),
                kind,
                ..
            } => *kind == sheep && inside(*x, PASTURE.0) && inside(*z, PASTURE.1),
            _ => false,
        });
        if found {
            return true;
        }
    }
    false
}

/// The resident memory of the test process in kB.
fn resident() -> u64 {
    let status = std::fs::read_to_string("/proc/self/status").unwrap_or_default();
    let line = status.lines().find_map(|l| l.strip_prefix("VmRSS:"));
    line.and_then(|l| l.trim().trim_end_matches(" kB").parse().ok())
        .unwrap_or(0)
}

async fn sees(client: &mut TestClient, [x, y, z]: [i32; 3], block: &str) {
    let want = state(block);
    let until = clock::now() + Duration::from_secs(30);
    while client.block_at(x, y, z) != want {
        assert!(clock::now() < until, "no {block} at {x} {y} {z}");
        let _ = client.next_seen(Duration::from_millis(50)).await.unwrap();
    }
}
