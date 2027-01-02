//! What mobs do does not depend on the number of workers: two worlds with players, whose cows
//! walk, find paths, breed, fall, are led and are hit, record the same digest for every tick on
//! 1, 2 and 4 workers. Every paced phase goes to the workers, so a few mobs are enough.

use crate::common::clock;
use crate::common::clock::count_ticks;
use std::time::Duration;

mod scene;

use crate::common;

use common::plugins::{self, Dir};
use common::scene::{self as arrange, In};
use common::worlds::join;
use orewyn::config::Config;
use orewyn::instance::replay::{request, run};
use orewyn::instance::{Instance, WorldProviders};
use orewyn::kernel::replay::{ReplayError, ReplayFile, read};
use scene::{Viewer, idle, play, set_the_scene};

/// The fewest ticks of a recording.
const TICKS: usize = 400;
/// The dimensions of the two worlds and the height that their flat floor is walked on;
/// players join the overworld.
const DIMENSIONS: [(&str, i32); 2] = [("overworld", 63), ("the_nether", 127)];
const PLAYERS: [&str; 2] = ["Ann", "Bob"];
/// The world of each of [`DIMENSIONS`].
const WORLDS: [&str; 2] = ["orewyn:world", "orewyn:other"];
type Dimension = (&'static str, i32);

fn config(dir: &Dir, workers: usize, recording: &str) -> Config {
    let world = |name: &str, (dimension, floor): Dimension| {
        format!(
            "[worlds.\"{name}\"]\ntype = \"minecraft:{dimension}\"\ngame-mode = \"survival\"\nspawn = [0.5, {floor}.0, 0.5]\n\
             generator = \"test:flat\"\nphysics = \"vanilla:physics\"\n\
             mobs = \"test:stock\"\n\
             lighting = \"vanilla:lighting\"\n"
        )
    };
    let extra = format!(
        "[replay]\nrecord = true\npath = {recording:?}\nfull-outputs = true\n\
         [tick]\nworkers = {workers}\n[worlds]\ndefault = \"orewyn:world\"\nview-distance = 2\n{}{}",
        world(WORLDS[0], DIMENSIONS[0]),
        world(WORLDS[1], DIMENSIONS[1])
    );
    let mut config = plugins::config(dir, &extra);
    config.regions.share_small_phases = true;
    config
}

/// The ticks that the file of a running recording holds so far.
fn recorded(recording: &str) -> usize {
    match read(&std::fs::read(recording).unwrap_or_default()) {
        Ok(file) => file.ticks.len(),
        // The last record is still being written.
        Err(ReplayError::Truncated { ticks }) => ticks,
        Err(_) => 0,
    }
}

/// Records the scene on `workers` workers.
async fn record(dir: &Dir, workers: usize, recording: &str) -> ReplayFile {
    let config = config(dir, workers, recording);
    common::logs::capture();
    let recorder = request(&config).unwrap();
    let providers = WorldProviders::default();
    let instance = Instance::start_full(&config, Vec::new(), recorder, &providers)
        .await
        .inspect(count_ticks)
        .unwrap();
    // Only the summoned mobs, so that every run has the same scene.
    for world in WORLDS {
        arrange::gamerule(&In(&instance, world), "spawn_mobs", false);
    }
    let start = clock::now();
    let (ann, _) = join(&instance, "Ann").await;
    let (bob, _) = join(&instance, "Bob").await;
    let mut viewers = [ann, bob].map(|client| Viewer {
        client,
        seen: Vec::new(),
    });
    for v in &mut viewers {
        common::worlds::generated_chunks(&mut v.client).await;
    }
    arrange::teleport(&In(&instance, WORLDS[1]), "Bob", [0.5, 127.0, 0.5]);
    idle(&mut viewers, Duration::from_secs(4)).await;
    for ((world, (_, floor)), player) in WORLDS.into_iter().zip(DIMENSIONS).zip(PLAYERS) {
        set_the_scene(&instance, (world, floor), player);
    }
    play(&instance, &mut viewers).await;
    let whole = Duration::from_millis(50) * u32::try_from(TICKS + 40).unwrap();
    idle(
        &mut viewers,
        whole
            .saturating_sub(clock::since(start))
            .max(Duration::from_secs(5)),
    )
    .await;
    // An instance on a loaded machine ticks slower than 20 times a second.
    let patience = clock::now() + Duration::from_mins(3);
    while recorded(recording) < TICKS && clock::now() < patience {
        idle(&mut viewers, Duration::from_secs(1)).await;
    }
    drop(viewers);
    instance.shutdown().await;
    let file = read(&std::fs::read(recording).unwrap()).unwrap();
    let _ = std::fs::remove_file(recording);
    assert!(file.ticks.len() >= TICKS, "{} ticks", file.ticks.len());
    file
}

#[tokio::test(flavor = "multi_thread")]
async fn mobs_give_the_same_ticks_on_1_2_and_4_workers() {
    let dir = arrange::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_stock",
    ]));
    for (recorded, replayed) in [(1, [1, 2, 4]), (4, [4, 2, 1])] {
        let recording = std::env::temp_dir().join(format!(
            "orewyn-test-{}-mobs-{recorded}.orewynrpl",
            std::process::id()
        ));
        let recording = recording.display().to_string();
        let file = record(&dir, recorded, &recording).await;
        for workers in replayed {
            let config = config(&dir, workers, &recording);
            let outcome = run(&config, &file, Vec::new(), true).unwrap();
            assert_eq!(
                outcome.divergence.map(|d| d.to_string()),
                None,
                "recorded on {recorded} workers, replayed on {workers}"
            );
        }
    }
}
