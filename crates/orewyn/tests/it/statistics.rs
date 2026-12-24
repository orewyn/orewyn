//! What a player does is counted as vanilla counts it, sent when the statistics
//! screen asks, and kept.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::collections::BTreeMap;

use crate::common;

use common::building::{dig, joined, start, world};
use common::inventory::Player;
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::play::serverbound::MovePlayerPos;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, MoveFlags, PlayerActionKind,
};
use orewyn::tools::testclient::{Seen, TestClient};

mod blocks;
mod damage;

const MINED: [i32; 3] = [2, 63, 0];
const TABLE: [i32; 3] = [1, 63, 2];

/// The protocol ID of an entry of a registry.
fn id(registry: &str, name: &str) -> i32 {
    let path = concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../data/vanilla/26.4.1/reports/registries.json"
    );
    let report: serde_json::Value =
        serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap();
    let id = &report[registry]["entries"][format!("minecraft:{name}")]["protocol_id"];
    i32::try_from(id.as_i64().unwrap()).unwrap()
}

/// What the screen shows, by the IDs of the type and the key.
pub(crate) struct Screen(BTreeMap<(i32, i32), i32>);

impl Screen {
    pub(crate) async fn ask(client: &mut TestClient) -> Self {
        client.request_statistics().await.unwrap();
        for _ in 0..50 {
            for event in seen(client, 100).await {
                if let Seen::Statistics(stats) = event {
                    let stats = stats.into_iter().map(|(t, k, v)| ((t, k), v));
                    return Self(stats.collect());
                }
            }
        }
        panic!("no statistics arrived");
    }

    pub(crate) fn of(&self, kind: &str, registry: &str, key: &str) -> Option<i32> {
        let kind = id("minecraft:stat_type", kind);
        self.0.get(&(kind, id(registry, key))).copied()
    }

    pub(crate) fn custom(&self, key: &str) -> Option<i32> {
        self.of("custom", "minecraft:custom_stat", key)
    }

    pub(crate) fn item(&self, kind: &str, key: &str) -> Option<i32> {
        self.of(kind, "minecraft:item", key)
    }
}

async fn step(client: &mut TestClient, [x, y, z]: [f64; 3], on_ground: bool) {
    let flags = MoveFlags {
        on_ground,
        horizontal_collision: false,
    };
    let packet = MovePlayerPos { x, y, z, flags };
    client.send_packet(&packet).await.unwrap();
    seen(client, 60).await;
}

async fn craft_mine_walk(instance: &Instance, ann: &mut Player) {
    instance.command("give Ann oak_log 2");
    ann.wait(300).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.wait(300).await;
    ann.click(0, 0, 0, ContainerInput::QuickMove).await;
    ann.wait(300).await;

    instance.command(&format!(
        "setblock {} {} {} crafting_table",
        TABLE[0], TABLE[1], TABLE[2]
    ));
    ann.wait(300).await;
    ann.use_on(TABLE).await;
    ann.close().await;

    instance.command("clear Ann");
    instance.command("give Ann iron_pickaxe");
    instance.command("setblock 2 63 0 stone");
    ann.wait(300).await;
    ann.client.select_slot(0).await.unwrap();
    step(&mut ann.client, [0.5, 63.0, 0.5], true).await;
    dig(
        &mut ann.client,
        PlayerActionKind::StartDestroyBlock,
        MINED,
        9,
    )
    .await;
    ann.wait(1_500).await;
    dig(
        &mut ann.client,
        PlayerActionKind::StopDestroyBlock,
        MINED,
        10,
    )
    .await;
    ann.wait(1_500).await;

    for x in [1.0, 1.5, 2.0, 2.5, 3.0, 3.5] {
        step(&mut ann.client, [x, 63.0, 0.5], true).await;
    }
    step(&mut ann.client, [3.5, 63.4, 0.5], false).await;
    step(&mut ann.client, [3.5, 63.0, 0.5], true).await;
    ann.wait(2_000).await;
}

#[tokio::test]
async fn walking_mining_and_crafting_show_on_the_screen_and_are_kept() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    let config = world("survival", 0.5, Some(&folder));
    let instance = start(&config, "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    craft_mine_walk(&instance, &mut ann).await;
    dig(&mut ann.client, PlayerActionKind::DropItem, [0, 0, 0], 11).await;
    ann.wait(500).await;

    let screen = Screen::ask(&mut ann.client).await;
    assert_eq!(screen.custom("walk_one_cm"), Some(300));
    assert_eq!(screen.custom("jump"), Some(1));
    assert_eq!(screen.custom("interact_with_crafting_table"), Some(1));
    assert_eq!(screen.custom("drop"), Some(1));
    assert_eq!(screen.item("crafted", "oak_planks"), Some(8));
    assert_eq!(screen.of("mined", "minecraft:block", "stone"), Some(1));
    assert_eq!(screen.item("used", "iron_pickaxe"), Some(1));
    assert_eq!(screen.item("picked_up", "cobblestone"), Some(1));
    assert_eq!(screen.item("dropped", "iron_pickaxe"), Some(1));
    assert!(screen.custom("play_time").unwrap() > 20);

    // Then only what changed, as vanilla.
    let screen = Screen::ask(&mut ann.client).await;
    assert_eq!(screen.custom("walk_one_cm"), None);
    assert!(screen.custom("play_time").is_some());
    drop(ann);
    instance.shutdown().await;

    let stats = folder.join("players/stats");
    assert_eq!(std::fs::read_dir(stats).unwrap().count(), 1);
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let screen = Screen::ask(&mut ann).await;
    assert_eq!(screen.custom("walk_one_cm"), Some(300));
    assert_eq!(screen.custom("leave_game"), Some(1));
    assert_eq!(screen.item("crafted", "oak_planks"), Some(8));
    instance.shutdown().await;
}
