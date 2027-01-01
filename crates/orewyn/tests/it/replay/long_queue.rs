//! A player is sent more commands than one queue holds, and then TNT explodes beside a
//! cow. The replay has no client that reads the queue, and still records the same ticks.

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use std::time::Duration;

use crate::common;

use common::building::passes;
use common::plugins;
use common::scene;
use common::worlds::join;
use orewyn::instance::replay::{request, run};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::kernel::replay::read;
use orewyn::tools::testclient::Other;

/// More than a player's command queue holds.
const QUEUE: usize = 256;

use super::{recording_path, replay_table};

#[tokio::test(flavor = "multi_thread")]
async fn a_replay_sends_more_than_a_command_queue_holds() {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_stock",
    ]));
    let path = recording_path("long-queue");
    let extra = format!(
        "{}[worlds]\ndefault = \"orewyn:world\"\nview-distance = 2\n\
         [worlds.\"orewyn:world\"]\nspawn = [0.5, 63.0, 0.5]\ngenerator = \"test:flat\"\n\
         physics = \"vanilla:physics\"\nmobs = \"test:stock\"\n",
        replay_table(&path)
    );
    let config = plugins::config(&dir, &extra);
    let recorder = request(&config).unwrap();
    let providers = WorldProviders::default();
    let instance = Instance::start_full(&config, Vec::new(), recorder, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    common::worlds::generated_chunks(&mut ann).await;
    scene::summon(&instance, "cow", [3.5, 63.0, 3.5], "");
    // Each round changes nine chunks in view, so Ann is told of each.
    for round in 0..QUEUE / 9 + 8 {
        let block = ["stone", "air"][round % 2];
        for (x, z) in (-1..=1).flat_map(|x| (-1..=1).map(move |z| (x, z))) {
            scene::block(&instance, [x * 16, 70, z * 16], block);
        }
        // The last command of the round: the next round is a later tick, not the same change.
        passes(&mut ann, [16, 70, 16], block).await;
    }
    scene::block(&instance, [5, 63, 5], "tnt");
    scene::block(&instance, [5, 63, 6], "redstone_block");
    let deadline = clock::now() + Duration::from_mins(2);
    let mut exploded = false;
    while !exploded {
        assert!(clock::now() < deadline, "the TNT did not explode");
        let seen = ann.others_in(Duration::from_millis(100)).await.unwrap();
        exploded = seen.iter().any(|o| matches!(o, Other::Exploded { .. }));
    }
    drop(ann);
    instance.shutdown().await;
    let file = read(&std::fs::read(&path).unwrap()).unwrap();
    let _ = std::fs::remove_file(&path);
    let changes: usize = file
        .ticks
        .iter()
        .flat_map(|t| t.outputs.iter().flatten())
        .filter(|line| line.contains("ChunkChanged"))
        .count();
    assert!(changes > QUEUE, "{changes} chunk changes");
    let outcome = run(&config, &file, Vec::new(), true).unwrap();
    assert_eq!(outcome.divergence.map(|d| d.to_string()), None);
}
