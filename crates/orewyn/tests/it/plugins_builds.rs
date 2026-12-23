//! Large builds by plugins: more blocks than one tick takes, and a schematic with a filled
//! chest that a client opens (milestone 0.2.1).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, providers, state, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use orewyn::Instance;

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
    let messages = ann.wait(3000).await;
    // A plain write of 40000 blocks is refused; the build writes them over ticks.
    assert!(
        messages
            .iter()
            .any(|m| m.starts_with("over true, waiting ")),
        "{messages:?} {:#?}",
        common::logs::lines()
    );
    let gold = state("gold_block");
    assert_eq!(ann.client.block_at(-16, 70, -16), gold);
    assert_eq!(ann.client.block_at(23, 94, 23), gold);
    // The chest of the schematic, pasted after the build, holds its sticks.
    ann.use_on([2, 63, 0]).await;
    assert_eq!(ann.screen().at(0), some("stick", 7));
    instance.shutdown().await;
}
