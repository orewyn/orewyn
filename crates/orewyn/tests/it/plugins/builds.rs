//! Large builds by plugins: more blocks than one tick takes, a schematic with a filled chest
//! and a structure file that vanilla saved, which a client opens (milestone 0.2.1).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, providers, state, state_of, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use orewyn::instance::Instance;
use std::time::{Duration, Instant};

#[tokio::test]
async fn a_plugin_builds_over_a_tick_limit_and_places_filled_chests() {
    common::logs::capture();
    let dir = only("test:builds", "");
    let mut config = plugins::config(&dir, &world("creative", 0.5, None));
    // The hard deadline is wall-clock time. On a loaded machine the call that starts the build
    // passes it, and the trap forgets the build. Deadlines are tested in `plugins_limits`.
    config.plugin_limits.hard_deadline = Duration::from_secs(10);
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
        ((0, 63, 2), state_of("chest[facing=east]")),
        ((-1, 64, 2), state_of("oak_stairs[facing=west]")),
    ];
    let started = Instant::now();
    let mut messages = Vec::new();
    while !built
        .iter()
        .all(|&((x, y, z), block)| ann.client.block_at(x, y, z) == block)
    {
        assert!(
            started.elapsed() < Duration::from_secs(180)
                && !common::logs::has_line(&["the plugin trapped"]),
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
    ann.close().await;
    // The structure's void position keeps the ground, and its chest holds what vanilla saved.
    assert_eq!(ann.client.block_at(1, 63, 2), gold);
    ann.use_on([0, 63, 2]).await;
    assert_eq!(ann.screen().at(0), some("stick", 7));
    assert_eq!(ann.screen().at(4), some("diamond", 2));
    instance.shutdown().await;
}
