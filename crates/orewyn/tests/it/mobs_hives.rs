//! Bees and their hives: a bee gathers nectar and goes in, comes out later and leaves honey,
//! waits out the night, is saved inside, and flies out of a broken hive.

use crate::common::clock;
use crate::common::clock::{InGame, hurry};
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, EntityDataValue, PlayerActionKind};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::enchanted_tools::{self, equip};
use crate::mobs_hurt::{config, next, spawned};
use common::building::{joined, passes, registry_id, state_of};
use common::mobs::removed;
use common::worlds::no_others_for;

/// The index of a bee's flags, and the flag of its nectar.
const FLAGS: u8 = 18;
const NECTAR: i8 = 0x08;
const SILK_TOUCH: i32 = 34;

/// A hive that holds one bee that has been inside for `inside` of `min` ticks.
fn hive(nectar: u8, inside: u32, min: u32) -> String {
    format!(
        "beehive[facing=north]{{bees:[{{entity_data:{{id:\"minecraft:bee\",HasNectar:{nectar}b}},\
         ticks_in_hive:{inside},min_ticks_in_hive:{min}}}]}}"
    )
}

fn has_nectar(seen: &[Other], of: i32) -> bool {
    let flags = EntityDataValue::Byte { value: NECTAR };
    seen.iter().any(|o| {
        matches!(o, Other::Described { id, values }
            if *id == of && values.contains(&(FLAGS, flags.clone())))
    })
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
async fn a_bee_gathers_nectar_at_a_flower_and_takes_it_into_a_hive() {
    hurry();
    let (instance, mut ann) = meadow(&config(None)).await;
    instance.command("setblock 4 63 4 poppy");
    instance.command("setblock 4 64 -2 beehive[facing=south]");
    instance.command("summon bee 4.5 64 3.5");
    let seen = next(&mut ann, |s| !spawned(s, "bee").is_empty()).await;
    let bee = spawned(&seen, "bee")[0];

    let deadline = clock::now() + Duration::from_secs(90);
    let mut seen = Vec::new();
    while !removed(&seen, bee) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
    }
    assert!(has_nectar(&seen, bee), "{seen:#?}");
    instance.shutdown().await;
}

/// A path to a flower may end a block short of it. A bee that waited there gave the flower
/// up after 30 seconds, and often flew out of sight.
#[tokio::test]
async fn a_bee_just_above_a_flower_flies_down_to_it() {
    let (instance, mut ann) = meadow(&config(None)).await;
    instance.command("setblock 4 63 4 poppy");
    instance.command("summon bee 4.18 64.58 4.63");
    let seen = next(&mut ann, |s| !spawned(s, "bee").is_empty()).await;
    let bee = spawned(&seen, "bee")[0];

    let deadline = clock::now() + Duration::from_secs(50);
    let mut seen = Vec::new();
    while !has_nectar(&seen, bee) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bee_that_comes_out_leaves_its_nectar_as_honey() {
    let (instance, mut ann) = meadow(&config(None)).await;
    instance.command(&format!("setblock 4 63 0 {}", hive(1, 2_370, 2_400)));

    let seen = next(&mut ann, |s| !spawned(s, "bee").is_empty()).await;

    let bee = spawned(&seen, "bee")[0];
    assert!(!has_nectar(&seen, bee), "{seen:#?}");
    let full = "beehive[facing=north,honey_level=1]";
    at_block(&mut ann, [4, 63, 0], full).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bee_stays_in_at_night_and_is_still_there_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let saved = config(Some(dir.path()));
    let (instance, mut ann) = meadow(&saved).await;
    instance.command("time set midnight");
    instance.command(&format!("setblock 4 63 0 {}", hive(0, 600, 600)));
    passes(&mut ann, [4, 63, 0], "beehive[facing=north]").await;
    no_others_for(&mut ann, 3_000, a_bee()).await;
    instance.shutdown().await;

    let (instance, mut ann) = meadow(&saved).await;
    instance.command("time set day");
    next(&mut ann, |s| !spawned(s, "bee").is_empty()).await;
    instance.shutdown().await;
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
