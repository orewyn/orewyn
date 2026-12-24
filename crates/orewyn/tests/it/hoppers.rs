//! Hoppers in a running instance: they pick up what lies on them, feed a furnace, show it to
//! a player with the screen open, and stop under a signal.

use crate::common;

use common::building::{assert_blocks, joined, start, state_of, world};
use common::inventory::{Player, some};
use common::worlds::seen;

const FURNACE: [i32; 3] = [2, 63, 0];

#[tokio::test]
async fn hoppers_pick_up_drops_and_feed_a_furnace() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 furnace");
    instance.command("setblock 2 64 0 hopper[facing=down]");
    instance.command("setblock 3 63 0 hopper[facing=west]");
    ann.wait(500).await;
    ann.use_on(FURNACE).await;
    // Sand drops on the upper hopper and a log, as fuel, on the one at the side.
    instance.command("setblock 2 65 0 sand");
    instance.command("setblock 2 65 0 air destroy");
    instance.command("setblock 3 64 0 oak_log");
    instance.command("setblock 3 64 0 air destroy");
    // The open screen fills as the items arrive, and the furnace cooks.
    ann.wait(3_000).await;
    assert_eq!(ann.screen().at(0), some("sand", 1));
    assert_blocks(
        &ann.client,
        &[(FURNACE, state_of("furnace[facing=north,lit=true]"))],
    );
    ann.wait(10_000).await;
    assert_eq!(ann.screen().at(2), some("glass", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hopper_that_never_held_anything_works_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 hopper");
    seen(&mut ann, 500).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 64 0 sand");
    instance.command("setblock 2 64 0 air destroy");
    ann.wait(2_000).await;
    ann.use_on([2, 63, 0]).await;
    assert_eq!(ann.screen().at(0), some("sand", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_signal_holds_a_hopper() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 hopper");
    seen(&mut ann, 500).await;
    instance.command("setblock 3 63 0 redstone_block");
    seen(&mut ann, 500).await;
    assert_blocks(&ann, &[([2, 63, 0], state_of("hopper[enabled=false]"))]);
    instance.command("setblock 3 63 0 air");
    seen(&mut ann, 500).await;
    assert_blocks(&ann, &[([2, 63, 0], state_of("hopper"))]);
    instance.shutdown().await;
}
