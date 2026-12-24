//! `orewyn:player/break-block` and `place-block`: plugins hear them, refuse them and change
//! what a block drops (issue #511).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

mod uses;

use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, PlayerActionKind};

use crate::common;
use common::building::{dig, item, providers, state, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::join;

/// Instance, world and region scope.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];

const FLOOR: [i32; 3] = [2, 62, 0];
/// The block on that floor, and the one above it.
const ON_FLOOR: [i32; 3] = [2, 63, 0];
const ABOVE: [i32; 3] = [2, 64, 0];

/// Ann in a world of `mode`, with only the plugin `id`.
async fn ann_with(id: &str, mode: &str, scope: &str) -> (Instance, Player, plugins::Dir) {
    let dir = only(id, scope);
    let config = plugins::config(&dir, &world(mode, 0.5, None));
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let ann = player(&instance, "Ann").await;
    (instance, ann, dir)
}

async fn player(instance: &Instance, name: &str) -> Player {
    let (mut client, _) = join(instance, name).await;
    client.move_to(0.5, 63.0, 0.5).await.unwrap();
    let mut player = Player::new(client);
    player.wait(500).await;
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

async fn give(instance: &Instance, ann: &mut Player, name: &str) {
    instance.command(&format!("give Ann {name}"));
    ann.until(|p| p.own.at(36) == some(name, 1)).await;
}

#[tokio::test]
async fn a_cancelled_break_and_place_keep_the_block_for_both_clients() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:build-stop", "survival", scope).await;
        let mut bob = player(&instance, "Bob").await;
        instance.command("setblock 2 63 0 torch");
        ann.wait(500).await;
        break_at(&mut ann, ON_FLOOR, 1).await;
        bob.wait(300).await;
        assert_eq!(at(&ann.client, ON_FLOOR), state("torch"), "{scope}");
        assert_eq!(at(&bob.client, ON_FLOOR), state("torch"), "{scope}");
        assert_eq!(ann.own.total(item("torch")), 0, "{scope}");

        instance.command("setblock 2 63 0 air");
        give(&instance, &mut ann, "stone").await;
        use_on_floor(&mut ann, 2).await;
        bob.wait(300).await;
        assert_eq!(at(&ann.client, ON_FLOOR), state("air"), "{scope}");
        assert_eq!(at(&bob.client, ON_FLOOR), state("air"), "{scope}");
        assert_eq!(ann.own.at(36), some("stone", 1), "{scope}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_door_and_a_bed_are_each_one_event_with_both_blocks() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:build-see", "creative", scope).await;
        ann.client
            .set_creative_slot(36, item("oak_door"))
            .await
            .unwrap();
        let told = use_on_floor(&mut ann, 1).await;
        let placed = "place minecraft:oak_door 2";
        assert_eq!(told, [placed], "{scope}");
        assert_ne!(at(&ann.client, ON_FLOOR), state("air"), "{scope}");
        assert_ne!(at(&ann.client, ABOVE), state("air"), "{scope}");

        let told = break_at(&mut ann, ABOVE, 2).await;
        assert_eq!(told, ["break minecraft:oak_door 2"], "{scope}");
        assert_eq!(at(&ann.client, ON_FLOOR), state("air"), "{scope}");
        assert_eq!(at(&ann.client, ABOVE), state("air"), "{scope}");

        // The player faces south, so the head of the bed lies south of its foot.
        ann.client
            .set_creative_slot(36, item("red_bed"))
            .await
            .unwrap();
        let head = [2, 63, 1];
        let told = use_on_floor(&mut ann, 3).await;
        assert_eq!(told, ["place minecraft:red_bed 2"], "{scope}");
        assert_ne!(at(&ann.client, head), state("air"), "{scope}");
        let told = break_at(&mut ann, ON_FLOOR, 4).await;
        assert_eq!(told, ["break minecraft:red_bed 2"], "{scope}");
        assert_eq!(at(&ann.client, head), state("air"), "{scope}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_changes_the_drops_and_the_experience() {
    for scope in SCOPES {
        for (id, lies, diamonds, points) in [
            ("test:build-see", "torch", 0, 0),
            ("test:build-change", "diamond", 2, 7),
            ("test:build-none", "torch", 0, 0),
        ] {
            let (instance, mut ann, _dir) = ann_with(id, "survival", scope).await;
            instance.command("setblock 2 63 0 torch");
            ann.wait(500).await;
            let told = break_at(&mut ann, ON_FLOOR, 1).await;
            if id == "test:build-see" {
                assert_eq!(told, ["break - 1 minecraft:torch*1"], "{scope}");
            }
            // Onto what the block dropped.
            ann.client.move_to(2.5, 63.0, 0.5).await.unwrap();
            ann.wait(1_500).await;
            let kept = if id == "test:build-none" {
                0
            } else {
                diamonds.max(1)
            };
            assert_eq!(ann.own.total(item(lies)), kept, "{scope} {id}");
            assert_eq!(ann.own.total(item("diamond")), diamonds, "{scope} {id}");
            let total = ann.experience.map_or(0, |(_, total)| total);
            assert_eq!(total, points, "{scope} {id}");
            instance.shutdown().await;
        }
    }
}
