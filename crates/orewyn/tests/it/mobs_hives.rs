//! Hives with bees inside: they fly out of a broken hive, and stay in one that is mined with
//! silk touch.

use crate::common::clock;
use crate::common::clock::InGame;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, PlayerActionKind};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::enchanted_tools::{self, equip};
use crate::mobs_hurt::{config, next, spawned};
use common::building::{joined, registry_id, state_of};
use common::worlds::no_others_for;

const SILK_TOUCH: i32 = 34;

/// A hive that holds one bee that has been inside for `inside` of `min` ticks.
fn hive(nectar: u8, inside: u32, min: u32) -> String {
    format!(
        "beehive[facing=north]{{bees:[{{entity_data:{{id:\"minecraft:bee\",HasNectar:{nectar}b}},\
         ticks_in_hive:{inside},min_ticks_in_hive:{min}}}]}}"
    )
}

/// Waits for the block at `at` to be `wanted`; returns what was seen meanwhile.
async fn at_block(client: &mut TestClient, at: [i32; 3], wanted: &str) -> Vec<Other> {
    let [x, y, z] = at;
    let wanted = state_of(wanted);
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while client.block_at(x, y, z) != wanted {
        assert!(clock::now() < deadline, "no {wanted:?} at {at:?}");
        seen.extend(client.others_in(Duration::from_millis(100)).await.unwrap());
    }
    seen
}

/// Whether this shows a bee that comes into view.
fn a_bee() -> impl Fn(&Other) -> bool {
    let bee = registry_id("entity_type", "bee");
    move |o| matches!(o, Other::Spawned { kind, .. } if *kind == bee)
}

async fn meadow(extra: &str) -> (Instance, TestClient) {
    let instance = scene::start(extra, "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

#[tokio::test]
async fn a_broken_hive_lets_its_bees_out() {
    let (instance, mut ann) = meadow(&config(None)).await;
    instance.command("time set midnight");
    instance.command(&format!("setblock 2 63 0 {}", hive(0, 0, 600)));
    ann.others_in(Duration::from_secs(1)).await.unwrap();

    instance.command("setblock 2 63 0 air destroy");

    next(&mut ann, |s| !spawned(s, "bee").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hive_mined_with_silk_touch_keeps_its_bees() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = enchanted_tools::ann(&instance).await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, 36, "netherite_axe", (SILK_TOUCH, 1), 0).await;
    instance.command("time set midnight");
    instance.command(&format!("setblock 2 63 0 {}", hive(0, 0, 600)));
    ann.wait(500).await;

    let at = [2, 63, 0];
    let started = PlayerActionKind::StartDestroyBlock;
    ann.client.dig(started, at, BlockFace::Up, 1).await.unwrap();
    // The dig takes its time, and no bee comes out meanwhile.
    no_others_for(&mut ann.client, 1_500, a_bee()).await;
    let stopped = PlayerActionKind::StopDestroyBlock;
    ann.client.dig(stopped, at, BlockFace::Up, 2).await.unwrap();
    let seen = at_block(&mut ann.client, at, "air").await;

    assert!(spawned(&seen, "bee").is_empty(), "{seen:#?}");
    no_others_for(&mut ann.client, 2_000, a_bee()).await;
    instance.shutdown().await;
}
