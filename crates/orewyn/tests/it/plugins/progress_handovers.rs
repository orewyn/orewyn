//! A plugin tells of items that pass between a player and its mobs, and of the item that an
//! allay drops at a block.

use super::progress::{trade, with_vanillas_advancements};
use crate::common;
use crate::mobs_hurt::{next, spawned};

use common::building::with_mobs;
use common::plugins;
use common::reload;
use common::scene;
use common::worlds::join;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use std::time::Duration;

#[tokio::test]
async fn items_that_a_plugin_passes_between_a_player_and_a_mob_count_for_advancements() {
    let dir = scene::add(plugins::package_of("orewyn_test_progress"));
    let world = with_vanillas_advancements(&dir);
    let extra = format!("keep-alive-interval-ms = 100\n{}{world}", reload::FAST);
    let running = reload::start_on(dir, &with_mobs(&extra), "stone").await;
    let (mut ann, _) = join(&running.instance, "Ann").await;
    // Each goes into the next hotbar slot.
    let items = [
        "brush",
        "stick",
        "feather",
        "amethyst_shard",
        "armadillo_scute",
    ];
    for item in items {
        scene::give(&running.instance, "Ann", item, 1);
    }
    ann.seen_for(Duration::from_millis(1000)).await.unwrap();
    scene::block(&running.instance, [3, 63, 3], "note_block");

    let mut summoned = async |at: [f64; 3], age: i32| {
        let data = format!(
            "{{NoAI:1b,Age:{age},variant:\"minecraft:ashen\",\
             equipment:{{body:{{id:\"minecraft:wolf_armor\",count:1}}}}}}"
        );
        scene::summon(&running.instance, "wolf", at, &data);
        let seen = next(&mut ann, |s| !spawned(s, "wolf").is_empty()).await;
        spawned(&seen, "wolf")[0]
    };
    let grown = summoned([0.5, 63.0, 1.5], 0).await;
    let pup = summoned([1.5, 63.0, 0.5], -24000).await;

    let hand = InteractionHand::MainHand;
    // The stick, on the wolf that is no baby.
    ann.select_slot(1).await.unwrap();
    ann.seen_for(Duration::from_millis(500)).await.unwrap();
    let told = trade(&mut ann, grown, hand).await;
    assert!(!told.says("done: test:fetched"), "no baby: {told:?}");
    let earned = [
        "test:used",
        "test:fetched",
        "test:delivered",
        "test:noted",
        "minecraft:husbandry/repair_wolf_armor",
    ];
    for (slot, advancement) in (0..).zip(earned) {
        ann.select_slot(slot).await.unwrap();
        // The plugin reads the held slot of the tick before.
        ann.seen_for(Duration::from_millis(500)).await.unwrap();
        let told = trade(&mut ann, pup, hand).await;
        let done = format!("done: {advancement}");
        assert!(told.says(&done), "{advancement}: {told:?}");
    }
    running.shutdown().await;
}
