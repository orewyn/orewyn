//! With the `metrics` feature the kernel keeps the time of each step of a tick.

#![cfg(feature = "metrics")]

use crate::common;
use crate::common::clock::count_ticks;
use orewyn_model::clock::{Clock, SystemClock};

use common::building::{joined, providers, world};
use common::movement::PATIENCE;
use common::worlds::seen;
use orewyn::config::Config;
use orewyn::instance::Instance;

/// Steps that every tick of an instance with a player in a world runs.
const STEPS: [&str; 14] = [
    "prepare",
    "events",
    "chunks",
    "blocks",
    "blocks.scheduled",
    "blocks.fluids",
    "blocks.random",
    "blocks.falling",
    "block_entities",
    "game_tests",
    "systems",
    "publish",
    "block_flush",
    "player_tracking",
];

#[tokio::test]
async fn each_step_of_a_tick_is_timed() {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let settings = world("creative", 0.5, None);
    let config = Config::from_toml(&format!(
        "bind = \"127.0.0.1\"\nport = 0\nonline-mode = false\ndata-dir = {data:?}\n{settings}"
    ))
    .expect("test config");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    let stats = instance.kernel_stats();
    let _ = stats.steps().take();
    let deadline = SystemClock.now() + PATIENCE;
    let mut steps = stats.steps().take();
    while !STEPS.iter().all(|s| steps.contains_key(s)) && SystemClock.now() < deadline {
        seen(&mut ann, 100).await;
        steps.extend(stats.steps().take());
    }
    for step in STEPS {
        assert!(steps.contains_key(step), "no time of `{step}` in {steps:?}");
    }
    instance.shutdown().await;
}
