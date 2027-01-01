//! Breaking an ore gives experience orbs, as vanilla (issue #848).

use crate::common::clock;
use crate::common::clock::hurry;
use crate::common::scene;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;

use crate::common;
use crate::enchanted_tools::{self, equip};
use common::building::{dig, joined, start_plugins, state, state_of, world};
use common::clients::only;
use common::inventory::Player;
use common::movement::PATIENCE;
use common::worlds::seen_for_ticks;

/// Its number in the enchantment registry.
const SILK_TOUCH: i32 = 34;

/// The block on the floor that the tests break.
const AT: [i32; 3] = [2, 63, 0];

pub(super) async fn ann_in(instance: &Instance, held: &str) -> Player {
    // With its chunks, or a `setblock` right after finds the position not loaded.
    let mut client = joined(instance, "Ann").await;
    client.move_to(0.5, 63.0, 0.5).await.unwrap();
    let mut ann = Player::new(client);
    instance.command(&format!("give Ann {held}"));
    ann.until(|p| p.own.at(36).is_some()).await;
    ann
}

/// Waits until Ann sees `block` at `at`.
async fn sees(ann: &mut Player, [x, y, z]: [i32; 3], block: &str) {
    let want = state_of(block);
    ann.until(|p| p.client.block_at(x, y, z) == want).await;
}

/// Mines a fresh `block` at [`AT`] in survival mode. Returns what Ann was told.
async fn mine(instance: &Instance, ann: &mut Player, sequence: i32, block: &str) -> Vec<String> {
    instance.command(&format!("setblock 2 63 0 {block}"));
    sees(ann, AT, block).await;
    let start = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, start, AT, sequence).await;
    let mut told = ann.until_acked(sequence).await;
    let arrived = seen_for_ticks(instance, &mut ann.client, 30).await;
    told.extend(ann.take(arrived));
    let stop = PlayerActionKind::StopDestroyBlock;
    dig(&mut ann.client, stop, AT, sequence + 1).await;
    told.extend(ann.until_acked(sequence + 1).await);
    let deadline = clock::now() + PATIENCE;
    while ann.client.block_at(AT[0], AT[1], AT[2]) != state("air") {
        assert!(clock::now() < deadline, "{block} did not break");
        told.extend(ann.wait(100).await);
    }
    told
}

/// Every point that Ann has taken from orbs.
fn total(ann: &Player) -> i32 {
    ann.experience.map_or(0, |(_, total)| total)
}

#[tokio::test]
async fn a_mined_diamond_ore_drops_orbs_that_the_player_collects() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_in(&instance, "netherite_pickaxe").await;
    mine(&instance, &mut ann, 1, "diamond_ore").await;
    ann.until(|p| total(p) >= 3).await;
    ann.stays(1_500, |p| (3..=7).contains(&total(p))).await;
    assert!(!ann.collected.is_empty());
    instance.shutdown().await;
}

#[tokio::test]
async fn no_orbs_with_silk_touch_in_creative_with_the_rule_off_or_from_iron() {
    hurry();
    for (mode, silk, rule, block) in [
        ("survival", true, true, "diamond_ore"),
        ("creative", false, true, "diamond_ore"),
        ("survival", false, false, "diamond_ore"),
        ("survival", false, true, "iron_ore"),
    ] {
        let instance = scene::start(&world(mode, 0.5, None), "stone").await;
        instance.command(&format!("gamerule block_drops {rule}"));
        let mut ann = if silk {
            let mut ann = enchanted_tools::ann(&instance).await;
            ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
            let on = (SILK_TOUCH, 1);
            equip(&instance, &mut ann, 36, "netherite_pickaxe", on, 0).await;
            // `equip` leaves them in survival.
            ann
        } else {
            ann_in(&instance, "netherite_pickaxe").await
        };
        mine(&instance, &mut ann, 1, block).await;
        ann.stays(1_500, |p| total(p) == 0).await;
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn the_break_event_starts_at_what_coal_ore_gives() {
    hurry();
    let dir = only("test:build-see");
    let instance = start_plugins(&scene::add(dir.clone()), &world("survival", 0.5, None)).await;
    let mut ann = ann_in(&instance, "netherite_pickaxe").await;
    let mut said = 0;
    // Coal gives 0 to 2 points, so a few of them.
    for dug in 0..6 {
        let mut told = mine(&instance, &mut ann, 2 * dug + 1, "coal_ore").await;
        // The plugin tells of each break, a tick or more after it.
        let deadline = clock::now() + PATIENCE;
        while !told.iter().any(|text| text.starts_with("break ")) {
            assert!(clock::now() < deadline, "no report of dig {dug}");
            told.extend(ann.wait(100).await);
        }
        for text in told {
            let points = text.split_once(" xp ").map(|(_, p)| p.parse::<i32>());
            said += points.map_or(0, Result::unwrap);
        }
    }
    assert!((0..=12).contains(&said), "{said}");
    ann.until(|p| total(p) >= said).await;
    ann.stays(2_000, |p| total(p) == said).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ore_that_a_command_or_a_players_tnt_destroys_drops_orbs() {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_in(&instance, "stick").await;
    instance.command("setblock 2 63 0 diamond_ore");
    sees(&mut ann, AT, "diamond_ore").await;
    instance.command("setblock 2 63 0 air destroy");
    ann.until(|p| total(p) > 0).await;
    instance.shutdown().await;

    // Creative, so that the explosion does not hurt her.
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let mut ann = ann_in(&instance, "flint_and_steel").await;
    instance.command("setblock 2 63 0 diamond_ore");
    instance.command("setblock 3 63 0 tnt");
    sees(&mut ann, [3, 63, 0], "tnt").await;
    ann.use_on([3, 63, 0]).await;
    ann.until(|p| total(p) > 0).await;
    instance.shutdown().await;
}
