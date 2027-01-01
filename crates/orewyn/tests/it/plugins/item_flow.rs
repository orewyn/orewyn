//! `orewyn:world/item-flow`: a plugin hears where items come from and where they go, and what it
//! adds up is what there is (issue #1197).

use crate::common::recipes;
use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Stack;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};

use crate::common;
use crate::common::clock;
use crate::common::movement::PATIENCE;
use common::building::{dig, item, standing, start_plugins, world};
use common::inventory::Player;
use common::plugins;

/// Where the torch and then the chest stand, beside Ann.
const BESIDE: [i32; 3] = [1, 63, 0];

/// The flows that the plugin tells and the latest totals, asked again until `done` holds
/// for them: a flow reaches the plugin some ticks after what it tells of.
async fn report(ann: &mut Player, done: impl Fn(&[String]) -> bool) -> Vec<String> {
    let deadline = clock::now() + PATIENCE;
    let mut flows = Vec::new();
    loop {
        ann.client.select_slot(0).await.unwrap();
        ann.client.select_slot(7).await.unwrap();
        let end = |_: &Player, said: &[String]| said.iter().any(|m| m == "end");
        let mut told = ann.until_said(end).await;
        flows.extend(told.extract_if(.., |m| m.starts_with("flow ")));
        told.retain(|m| m != "end");
        let all: Vec<String> = flows.iter().chain(&told).cloned().collect();
        if done(&all) {
            return all;
        }
        assert!(clock::now() < deadline, "{all:#?}");
    }
}

/// Turns one of two logs into planks in the player's own grid.
async fn craft_planks(instance: &Instance, ann: &mut Player) {
    scene::give(instance, "Ann", "oak_log", 2);
    ann.until(|p| p.own.total(item("oak_log")) == 2).await;
    ann.pick(37).await;
    ann.click(0, 1, 1, ContainerInput::Pickup).await;
    ann.pick(37).await;
    ann.wait(300).await;
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    ann.until(|p| p.own.total(item("oak_planks")) == 4).await;
}

async fn mine_torch(instance: &Instance, ann: &mut Player) {
    scene::block(instance, [1, 63, 0], "torch");
    ann.wait(300).await;
    let start = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, start, BESIDE, 1).await;
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
    ann.until(|p| p.own.total(item("torch")) == 1).await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
}

/// Opens a chest that a loot table fills, and returns what is in it.
async fn open_loot_chest(instance: &Instance, ann: &mut Player) -> Vec<Stack> {
    scene::block(
        instance,
        [1, 63, 0],
        "chest{LootTable:\"minecraft:chests/simple_dungeon\"}",
    );
    ann.wait(300).await;
    ann.use_on(BESIDE).await;
    ann.until(|p| p.open.is_some()).await;
    let slots = ann.screen().slots.iter().filter(|s| s.0 < 27);
    let held: Vec<Stack> = slots.map(|s| s.1).collect();
    ann.close().await;
    held
}

#[tokio::test]
async fn the_flows_name_their_causes_and_add_up_to_what_there_is() {
    // The second plugin claims the loot of the chest, which Orewyn does not fill itself.
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flow",
        "orewyn_test_loot_fill",
    ]));
    common::logs::capture();
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let instance = start_plugins(&dir, &world("survival", 0.5, Some(&folder))).await;
    let mut ann = standing(&instance, "Ann", 500).await;

    instance.command("give Ann stone 10");
    ann.until(|p| p.own.total(item("stone")) == 10).await;
    craft_planks(&instance, &mut ann).await;
    mine_torch(&instance, &mut ann).await;
    let chest = open_loot_chest(&instance, &mut ann).await;
    ann.client.select_slot(8).await.unwrap();
    ann.until(|p| p.own.total(item("diamond")) == 3).await;
    ann.client.select_slot(0).await.unwrap();
    ann.wait(200).await;
    // One stone, thrown far enough that Ann does not take it back.
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    ann.until(|p| p.own.total(item("stone")) == 9).await;

    let loot = |m: &String| m.starts_with("flow Loot ") && m.ends_with("nothing>block");
    let flows = [
        "flow Command minecraft:stone 10 nothing>player",
        "flow Crafted minecraft:oak_log 1 player>nothing",
        "flow Crafted minecraft:oak_planks 4 nothing>player",
        "flow Mined minecraft:torch 1 nothing>entity",
        "flow PickedUp minecraft:torch 1 entity>player",
        "flow Plugin minecraft:diamond 3 nothing>player",
        "flow Dropped minecraft:stone 1 player>entity",
    ];
    let done = |told: &[String]| {
        flows.iter().all(|f| told.iter().any(|m| m == f)) && told.iter().any(loot)
    };
    let told = report(&mut ann, done).await;
    for flow in flows {
        assert!(told.iter().any(|m| m == flow), "{flow}: {told:#?}");
    }
    assert!(told.iter().any(loot), "{told:#?}");

    let totals: Vec<(&str, i32)> = told
        .iter()
        .filter_map(|m| m.strip_prefix("total minecraft:")?.split_once(' '))
        .map(|(name, n)| (name, n.parse().unwrap()))
        .collect();
    let in_chest = |id| {
        chest
            .iter()
            .filter(|s| s.item == id)
            .map(|s| s.count)
            .sum::<i32>()
    };
    for &(name, total) in &totals {
        let id = item(name);
        let thrown = i32::from(name == "stone");
        assert_eq!(
            total,
            ann.own.total(id) + in_chest(id) + thrown,
            "{name} {told:#?}"
        );
    }
    for name in ["stone", "oak_log", "oak_planks", "torch", "diamond"] {
        assert!(totals.iter().any(|t| t.0 == name), "{name} {told:#?}");
    }
    for stack in &chest {
        let known = totals.iter().any(|t| item(t.0) == stack.item);
        assert!(known, "a chest item has no total: {stack:?} {told:#?}");
    }
    instance.shutdown().await;
}

/// Breaks the shulker box beside Ann by hand, which takes a few seconds, and picks it up.
async fn mine_box(ann: &mut Player) {
    dig(
        &mut ann.client,
        PlayerActionKind::StartDestroyBlock,
        BESIDE,
        1,
    )
    .await;
    ann.wait(4_000).await;
    dig(
        &mut ann.client,
        PlayerActionKind::StopDestroyBlock,
        BESIDE,
        1,
    )
    .await;
    ann.wait(300).await;
    ann.client.move_to(1.5, 63.0, 0.5).await.unwrap();
    ann.until(|p| p.own.total(item("shulker_box")) == 1).await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
}

#[tokio::test]
async fn what_a_machine_makes_has_a_source_and_what_is_inside_an_item_is_counted() {
    let dir = plugins::package_of("orewyn_test_flow");
    common::logs::capture();
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let instance = start_plugins(&dir, &world("survival", 0.5, Some(&folder))).await;
    let mut ann = standing(&instance, "Ann", 500).await;

    instance
        .command("setblock 1 63 0 shulker_box{Items:[{Slot:0b,id:\"minecraft:stone\",count:5}]}");
    ann.wait(300).await;
    mine_box(&mut ann).await;
    instance.command("setblock 0 63 3 crafter{Items:[{Slot:0b,id:\"minecraft:oak_log\",count:2}]}");
    instance.command("setblock -3 63 0 water");
    instance.command(
        "setblock -4 63 0 dispenser[facing=east]{Items:[{Slot:0b,id:\"minecraft:bucket\",count:1}]}",
    );
    ann.wait(300).await;
    instance.command("setblock 0 63 4 redstone_block");
    instance.command("setblock -5 63 0 redstone_block");
    ann.wait(1_500).await;

    let flows = [
        "flow Command minecraft:stone 5 nothing>block",
        "flow Crafted minecraft:oak_planks 4 nothing>entity",
        "flow Crafted minecraft:water_bucket 1 nothing>block",
    ];
    let done = |told: &[String]| flows.iter().all(|f| told.iter().any(|m| m == f));
    let told = report(&mut ann, done).await;
    for flow in flows {
        assert!(told.iter().any(|m| m == flow), "{flow}: {told:#?}");
    }
    let unnamed = |m: &&String| m.starts_with("flow Other ") && m.contains(" nothing>");
    assert_eq!(told.iter().find(unnamed), None, "{told:#?}");
    assert!(
        told.iter().any(|m| m == "total minecraft:stone 5"),
        "{told:#?}"
    );
    instance.shutdown().await;
}
