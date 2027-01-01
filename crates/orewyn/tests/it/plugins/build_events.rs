//! `orewyn:player/break-block` and `place-block`: plugins hear them, refuse them and change
//! what a block drops (issue #511).

use crate::common::scene;
mod items;
mod uses;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};

use crate::common;
use common::building::{dig, item, standing, start_plugins, state, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;

const FLOOR: [i32; 3] = [2, 62, 0];
/// The block on that floor, and the one above it.
const ON_FLOOR: [i32; 3] = [2, 63, 0];
const ABOVE: [i32; 3] = [2, 64, 0];

/// Ann in a world of `mode`, with only the plugin `id`.
async fn ann_with(id: &str, mode: &str) -> (Instance, Player, plugins::Dir) {
    let dir = scene::add(only(id));
    common::logs::capture();
    let instance = start_plugins(&dir, &world(mode, 0.5, None)).await;
    let ann = on_the_floor(&instance, "Ann").await;
    (instance, ann, dir)
}

/// `name` at the spawn point, once the floor is there: no block is set or used before.
async fn on_the_floor(instance: &Instance, name: &str) -> Player {
    let mut player = standing(instance, name, 0).await;
    player.until(|p| at(&p.client, FLOOR).is_some()).await;
    player
}

fn at(client: &TestClient, [x, y, z]: [i32; 3]) -> Option<u32> {
    client.block_at(x, y, z)
}

async fn break_at(ann: &mut Player, block: [i32; 3], sequence: i32) -> Vec<String> {
    let start = PlayerActionKind::StartDestroyBlock;
    dig(&mut ann.client, start, block, sequence).await;
    ann.until_acked(sequence).await
}

/// Uses the held item on the top of the floor.
async fn use_on_floor(ann: &mut Player, sequence: i32) -> Vec<String> {
    let face = BlockFace::Up;
    ann.client.use_item_on(FLOOR, face, sequence).await.unwrap();
    ann.until_acked(sequence).await
}

/// `told`, or if the plugin had said nothing by then, what it says next.
async fn said(ann: &mut Player, told: Vec<String>) -> Vec<String> {
    if told.is_empty() {
        ann.until_said(|_, said| !said.is_empty()).await
    } else {
        told
    }
}

async fn give(instance: &Instance, ann: &mut Player, name: &str) {
    scene::stack(instance, "Ann", name);
    ann.until(|p| p.own.at(36) == some(name, 1)).await;
}

#[tokio::test]
async fn a_cancelled_break_and_place_keep_the_block_for_both_clients() {
    let (instance, mut ann, _dir) = ann_with("test:build-stop", "survival").await;
    let mut bob = on_the_floor(&instance, "Bob").await;
    scene::block(&instance, [2, 63, 0], "torch");
    let torch = |p: &Player| at(&p.client, ON_FLOOR) == state("torch");
    ann.until(torch).await;
    bob.until(torch).await;
    break_at(&mut ann, ON_FLOOR, 1).await;
    bob.stays(300, torch).await;
    assert_eq!(at(&ann.client, ON_FLOOR), state("torch"));
    assert_eq!(at(&bob.client, ON_FLOOR), state("torch"));
    assert_eq!(ann.own.total(item("torch")), 0);

    scene::block(&instance, [2, 63, 0], "air");
    let air = |p: &Player| at(&p.client, ON_FLOOR) == state("air");
    ann.until(air).await;
    bob.until(air).await;
    give(&instance, &mut ann, "stone").await;
    use_on_floor(&mut ann, 2).await;
    bob.stays(300, air).await;
    assert_eq!(at(&ann.client, ON_FLOOR), state("air"));
    assert_eq!(at(&bob.client, ON_FLOOR), state("air"));
    assert_eq!(ann.own.at(36), some("stone", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_door_and_a_bed_are_each_one_event_with_both_blocks() {
    let (instance, mut ann, _dir) = ann_with("test:build-see", "creative").await;
    ann.client
        .set_creative_slot(36, item("oak_door"))
        .await
        .unwrap();
    let told = use_on_floor(&mut ann, 1).await;
    let told = said(&mut ann, told).await;
    let placed = "place minecraft:oak_door 2";
    assert_eq!(told, [placed]);
    assert_ne!(at(&ann.client, ON_FLOOR), state("air"));
    assert_ne!(at(&ann.client, ABOVE), state("air"));

    let told = break_at(&mut ann, ABOVE, 2).await;
    let told = said(&mut ann, told).await;
    assert_eq!(told, ["break minecraft:oak_door 2"]);
    assert_eq!(at(&ann.client, ON_FLOOR), state("air"));
    assert_eq!(at(&ann.client, ABOVE), state("air"));

    // The player faces south, so the head of the bed lies south of its foot.
    ann.client
        .set_creative_slot(36, item("red_bed"))
        .await
        .unwrap();
    let head = [2, 63, 1];
    let told = use_on_floor(&mut ann, 3).await;
    let told = said(&mut ann, told).await;
    assert_eq!(told, ["place minecraft:red_bed 2"]);
    assert_ne!(at(&ann.client, head), state("air"));
    let told = break_at(&mut ann, ON_FLOOR, 4).await;
    let told = said(&mut ann, told).await;
    assert_eq!(told, ["break minecraft:red_bed 2"]);
    assert_eq!(at(&ann.client, head), state("air"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_changes_the_drops_and_the_experience() {
    for (id, lies, diamonds, points) in [
        ("test:build-see", "torch", 0, 0),
        ("test:build-change", "diamond", 2, 7),
        ("test:build-none", "torch", 0, 0),
    ] {
        let (instance, mut ann, _dir) = ann_with(id, "survival").await;
        scene::block(&instance, [2, 63, 0], "torch");
        ann.until(|p| at(&p.client, ON_FLOOR) == state("torch"))
            .await;
        let told = break_at(&mut ann, ON_FLOOR, 1).await;
        if id == "test:build-see" {
            let told = said(&mut ann, told).await;
            assert_eq!(told, ["break - 1 minecraft:torch*1"]);
        }
        // Onto what the block dropped.
        ann.client.move_to(2.5, 63.0, 0.5).await.unwrap();
        let kept = if id == "test:build-none" {
            0
        } else {
            diamonds.max(1)
        };
        let holds = |p: &Player| {
            p.own.total(item(lies)) == kept
                && p.own.total(item("diamond")) == diamonds
                && p.experience.map_or(0, |(_, total)| total) == points
        };
        ann.until(holds).await;
        // Nothing more comes of the drops, and nothing at all of none.
        let window = if kept == 0 { 1_500 } else { 500 };
        ann.stays(window, holds).await;
        assert_eq!(ann.own.total(item(lies)), kept, "{id}");
        assert_eq!(ann.own.total(item("diamond")), diamonds, "{id}");
        let total = ann.experience.map_or(0, |(_, total)| total);
        assert_eq!(total, points, "{id}");
        instance.shutdown().await;
    }
}
