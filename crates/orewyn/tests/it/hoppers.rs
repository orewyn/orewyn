//! Hoppers in a running instance: they pick up what lies on them, feed a furnace, show it to
//! a player with the screen open, and stop under a signal.

use crate::common;
use crate::common::recipes;

use common::building::{assert_blocks, joined, passes, start, state_of, world};
use common::inventory::{Player, some};
use common::worlds::stays;
use orewyn::tools::testclient::TestClient;

const FURNACE: [i32; 3] = [2, 63, 0];

#[tokio::test]
async fn hoppers_pick_up_drops_and_feed_a_furnace() {
    let (_world, config) = recipes::given(&world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 furnace");
    instance.command("setblock 2 64 0 hopper[facing=down]");
    instance.command("setblock 3 63 0 hopper[facing=west]");
    let side = state_of("hopper[facing=west]");
    ann.until(|p| p.client.block_at(3, 63, 0) == side).await;
    ann.use_on(FURNACE).await;
    // Sand drops on the upper hopper and a log, as fuel, on the one at the side.
    instance.command("setblock 2 65 0 sand");
    instance.command("setblock 2 65 0 air destroy");
    instance.command("setblock 3 64 0 oak_log");
    instance.command("setblock 3 64 0 air destroy");
    // The open screen fills as the items arrive, and the furnace cooks.
    let sand = some("sand", 1);
    let lit = state_of("furnace[facing=north,lit=true]");
    ann.until(|p| p.shows(&[(0, sand)]) && p.client.block_at(2, 63, 0) == lit)
        .await;
    assert_blocks(&ann.client, &[(FURNACE, lit)]);
    ann.until_shows(&[(2, some("glass", 1))]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hopper_that_never_held_anything_works_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 hopper");
    passes(&mut ann, [2, 63, 0], "hopper").await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 64 0 sand");
    instance.command("setblock 2 64 0 air destroy");
    ann.use_on([2, 63, 0]).await;
    ann.until_shows(&[(0, some("sand", 1))]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_signal_holds_a_hopper() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 hopper");
    passes(&mut ann, [2, 63, 0], "hopper").await;
    instance.command("setblock 3 63 0 redstone_block");
    passes(&mut ann, [2, 63, 0], "hopper[enabled=false]").await;
    assert_blocks(&ann, &[([2, 63, 0], state_of("hopper[enabled=false]"))]);
    instance.command("setblock 3 63 0 air");
    passes(&mut ann, [2, 63, 0], "hopper").await;
    assert_blocks(&ann, &[([2, 63, 0], state_of("hopper"))]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_full_block_above_keeps_items_from_a_hopper_unless_it_is_a_beehive() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 hopper");
    instance.command("setblock 4 63 0 hopper");
    // Sand drops inside the block that takes its place.
    for (x, block) in [(2, "stone"), (4, "beehive")] {
        instance.command(&format!("setblock {x} 64 0 sand"));
        instance.command(&format!("setblock {x} 64 0 {block} destroy"));
    }
    let beehive = state_of("beehive");
    ann.until(|p| p.client.block_at(4, 64, 0) == beehive).await;
    // Both drops fell at once: when one hopper holds its sand, the other had its chance.
    ann.use_on([4, 63, 0]).await;
    ann.until_shows(&[(0, some("sand", 1))]).await;
    ann.close().await;
    ann.use_on([2, 63, 0]).await;
    ann.until(|p| p.open.is_some()).await;
    ann.stays(500, |p| p.shows(&[(0, None)])).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_jukebox_that_a_hopper_fed_still_plays_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 2 63 0 jukebox");
    instance.command("setblock 3 63 0 redstone_lamp");
    passes(&mut ann, [3, 63, 0], "redstone_lamp").await;
    instance.command(
        "setblock 2 64 0 hopper{Items:[{Slot:0b,id:\"minecraft:music_disc_11\",count:1}]}",
    );
    let states = [
        ([2, 63, 0], "jukebox[has_record=true]"),
        ([3, 63, 0], "redstone_lamp[lit=true]"),
        ([2, 64, 0], "hopper[enabled=false]"),
    ];
    for (at, state) in states {
        passes(&mut ann, at, state).await;
    }
    let playing = states.map(|(at, state)| (at, state_of(state)));
    assert_blocks(&ann, &playing);
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // A neighbour update makes the lamp ask again.
    instance.command("setblock 4 63 0 stone");
    passes(&mut ann, [4, 63, 0], "stone").await;
    let still = |c: &TestClient| {
        let mut all = playing.iter();
        all.all(|&([x, y, z], state)| c.block_at(x, y, z) == state)
    };
    stays(&mut ann, 2_000, still).await;
    instance.shutdown().await;
}
