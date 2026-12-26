//! `host:entities`: a plugin finds the armour stands, frames, paintings, carts and boats that
//! a player placed, turns and dresses a stand and changes a frame, and the changes are saved.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::beds::spawned;
use common::building::{HOTBAR, item, joined, place, providers, world};
use common::inventory::Player;
use common::plugins::{self, Dir};
use common::worlds::{entity_kind, others_until, seen};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, EntityDataValue, InteractionHand,
};
use orewyn::tools::testclient::{Other, Seen, ShownEntity, TestClient};

/// The entity data index of the item in a frame, and of its turn.
const FRAME_ITEM: u8 = 9;
const FRAME_TURN: u8 = 10;

async fn start(dir: &Dir, config: &str) -> Instance {
    common::logs::capture();
    let config = plugins::config(dir, config);
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap()
}

/// Sends a command and reads the messages up to the one that starts with `last`.
async fn run(client: &mut TestClient, command: &str, last: &str) -> Vec<String> {
    client.command(command).await.unwrap();
    let mut said = Vec::new();
    while said.last().is_none_or(|m: &String| !m.starts_with(last)) {
        match client.next_seen(Duration::from_secs(10)).await.unwrap() {
            Some(Seen::Message(m)) => said.push(m),
            Some(_) => {}
            None => panic!("no `{last}`: {said:?} {:#?}", common::logs::lines()),
        }
    }
    said
}

async fn put(client: &mut TestClient, name: &str, at: [i32; 3], face: BlockFace, sequence: i32) {
    client.set_creative_slot(HOTBAR, item(name)).await.unwrap();
    client.use_item_on(at, face, sequence).await.unwrap();
    seen(client, 200).await;
}

fn shown(client: &TestClient, name: &str) -> ShownEntity {
    let kind = entity_kind(name);
    client.entities().find(|e| e.kind == kind).unwrap().clone()
}

/// A stand, a frame and a painting on a wall, and a chest minecart on a rail.
async fn place_each(ann: &mut TestClient) {
    let mut sequence = 0;
    for x in -1..=2 {
        for y in [62, 63] {
            sequence += 1;
            place(ann, "stone", [x, y, 3], sequence).await;
        }
    }
    let (up, north) = (BlockFace::Up, BlockFace::North);
    put(ann, "armor_stand", [2, 62, 1], up, 20).await;
    put(ann, "item_frame", [-1, 64, 3], north, 21).await;
    put(ann, "painting", [1, 63, 3], north, 22).await;
    put(ann, "rail", [-2, 62, 0], up, 23).await;
    put(ann, "chest_minecart", [-2, 63, 0], up, 24).await;
    put(ann, "oak_boat", [3, 62, 0], up, 25).await;
    let east = (-90.0, 30.0);
    ann.use_item(InteractionHand::MainHand, east, 26)
        .await
        .unwrap();
    seen(ann, 500).await;
}

fn line<'a>(said: &'a [String], kind: &str) -> &'a str {
    said.iter().find(|m| m.starts_with(kind)).unwrap()
}

#[tokio::test]
async fn a_plugin_finds_and_changes_placed_entities() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = plugins::package_of("orewyn_test_entities");
    let config = world("creative", 0.5, Some(&tmp.path().join("world")));
    let instance = start(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    place_each(&mut ann).await;

    let said = run(&mut ann, "stand placed", "listed").await;
    assert_eq!(said.last().unwrap(), "listed 5 0", "{said:?}");
    let stand = line(&said, "armor_stand");
    assert_eq!(stand, "armor_stand yaw=-180 turn=0 head=- hand=- frame=-");
    for kind in ["item_frame", "painting", "chest_minecart", "oak_boat"] {
        line(&said, kind);
    }

    assert_eq!(
        run(&mut ann, "stand decorate", "decorated").await.last(),
        Some(&"decorated, refused [true, true]".to_owned())
    );
    let others = ann.others_for(Duration::from_secs(1)).await.unwrap();
    assert!((shown(&ann, "armor_stand").yaw - 45.0).abs() < 0.1);
    assert!(
        others
            .iter()
            .any(|o| matches!(o, Other::Equipped { slots, .. }
            if slots.contains(&(5, Some(item("golden_helmet")))))),
        "{others:?}"
    );
    assert_framed(&shown(&ann, "item_frame"));
    let said = run(&mut ann, "stand placed", "listed").await;
    assert_eq!(
        line(&said, "armor_stand"),
        "armor_stand yaw=45 turn=0 head=golden_helmet hand=stick frame=-"
    );
    assert_eq!(
        line(&said, "item_frame"),
        "item_frame yaw=180 turn=2 head=- hand=- frame=diamond"
    );
    drop(ann);
    instance.shutdown().await;

    // What the plugin changed was saved.
    let instance = start(&dir, &config).await;
    let mut ann = joined(&instance, "Ann").await;
    seen(&mut ann, 1000).await;
    assert!((shown(&ann, "armor_stand").yaw - 45.0).abs() < 0.1);
    assert_framed(&shown(&ann, "item_frame"));
    run(&mut ann, "stand strip", "stripped").await;
    // The changes apply at the end of the tick.
    seen(&mut ann, 500).await;
    let said = run(&mut ann, "stand placed", "listed").await;
    assert_eq!(
        line(&said, "armor_stand"),
        "armor_stand yaw=45 turn=0 head=- hand=stick frame=-"
    );
    assert!(line(&said, "item_frame").ends_with("turn=0 head=- hand=- frame=-"));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_slot_that_a_plugin_filled_although_shut_stays_shut_to_players() {
    let dir = plugins::package_of("orewyn_test_entities");
    let instance = start(&dir, &world("creative", 0.5, None)).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.command("stand lock").await.unwrap();
    let got = others_until(&mut ann.client, |got| spawned(got).is_some()).await;
    let id = spawned(&got).unwrap();
    run(&mut ann.client, "stand decorate", "decorated").await;
    ann.wait(500).await;
    ann.client
        .use_entity(id, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.wait(1000).await;
    let helmet = item("golden_helmet");
    assert!(
        ann.own.slots.iter().all(|(_, s)| s.item != helmet),
        "{:?}",
        ann.own.slots
    );
    let said = run(&mut ann.client, "stand placed", "listed").await;
    assert!(
        line(&said, "armor_stand").contains("head=golden_helmet"),
        "{said:?}"
    );
    instance.shutdown().await;
}

fn assert_framed(frame: &ShownEntity) {
    let item = frame.metadata.get(&FRAME_ITEM);
    assert!(
        matches!(item, Some(EntityDataValue::ItemStack { .. })),
        "{frame:?}"
    );
    let turn = frame.metadata.get(&FRAME_TURN);
    assert!(turn.is_some(), "{frame:?}");
}
