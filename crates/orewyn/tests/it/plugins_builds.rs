//! Large builds by plugins: more blocks than one tick takes, and a schematic with a filled
//! chest that a client opens (milestone 0.2.1).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, providers, state, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use orewyn::instance::Instance;
use std::time::{Duration, Instant};

#[tokio::test]
async fn a_plugin_builds_over_the_limit_of_a_tick_and_pastes_a_filled_chest() {
    common::logs::capture();
    let dir = only("test:builds", "");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.say("build").await.unwrap();
    // The build takes as many ticks as the machine gives it, so wait for its last
    // blocks, never for a fixed time. The chest is pasted after the build.
    let gold = state("gold_block");
    let built = [
        ((-16, 70, -16), gold),
        ((23, 94, 23), gold),
        ((2, 63, 0), state("chest")),
    ];
    let started = Instant::now();
    let mut messages = Vec::new();
    while !built
        .iter()
        .all(|&((x, y, z), block)| ann.client.block_at(x, y, z) == block)
    {
        assert!(
            started.elapsed() < Duration::from_secs(180),
            "{messages:?} {:#?}",
            common::logs::lines()
        );
        messages.extend(ann.wait(200).await);
    }
    // A plain write of 40000 blocks is refused; the build writes them over ticks.
    assert!(
        messages
            .iter()
            .any(|m| m.starts_with("over true, waiting ")),
        "{messages:?} {:#?}",
        common::logs::lines()
    );
    // The chest of the schematic, pasted after the build, holds its sticks.
    ann.use_on([2, 63, 0]).await;
    assert_eq!(ann.screen().at(0), some("stick", 7));
    instance.shutdown().await;
}
