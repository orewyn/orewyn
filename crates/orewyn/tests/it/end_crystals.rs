//! Players place end crystals and set them off, and the columns of the End carry them
//! (issue #1279).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::protocol::generated::types::{BlockFace, InteractionHand, PlayerActionKind};
use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Fought, Other, ShownEntity, TestClient};

use crate::common;
use common::building::{HOTBAR, item, joined, start, world};
use common::worlds::{entity_kind, join, seen};

/// The entity data index of the plate under a crystal, which shows unless it says not.
const SHOW_BOTTOM: u8 = 9;

fn crystals(client: &TestClient) -> Vec<ShownEntity> {
    let kind = entity_kind("end_crystal");
    client
        .entities()
        .filter(|e| e.kind == kind)
        .cloned()
        .collect()
}

/// Puts a crystal on top of the block at `at` and returns what the client is then told.
async fn put(client: &mut TestClient, at: [i32; 3], sequence: i32) -> Vec<Other> {
    client
        .set_creative_slot(HOTBAR, item("end_crystal"))
        .await
        .unwrap();
    client
        .use_item_on(at, BlockFace::Up, sequence)
        .await
        .unwrap();
    client.others_for(Duration::from_secs(1)).await.unwrap()
}

fn spawned(got: &[Other]) -> Vec<i32> {
    let kind = entity_kind("end_crystal");
    got.iter()
        .filter_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_hit_crystal_explodes_and_takes_the_next_one_with_it() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("setblock 0 63 2 obsidian");
    instance.command("setblock 3 63 2 bedrock");
    ann.others_for(Duration::from_millis(500)).await.unwrap();
    // Stone holds none.
    assert_eq!(
        spawned(&put(&mut ann, [1, 62, 2], 1).await),
        Vec::<i32>::new()
    );
    assert_eq!(spawned(&put(&mut ann, [0, 63, 2], 2).await).len(), 1);
    assert_eq!(spawned(&put(&mut ann, [3, 63, 2], 3).await).len(), 1);
    // No second one stands where one is.
    assert_eq!(
        spawned(&put(&mut ann, [0, 63, 2], 4).await),
        Vec::<i32>::new()
    );
    let placed = crystals(&ann);
    assert_eq!(placed.len(), 2, "{placed:#?}");
    let off = Some(&EntityDataValue::Boolean { value: false });
    assert_eq!(placed[0].metadata.get(&SHOW_BOTTOM), off);
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    // The entities arrive with their chunks, so nothing may wait for the chunks and skip them.
    let got = ann.others_for(Duration::from_secs(10)).await.unwrap();
    let ids = spawned(&got);
    assert_eq!(ids.len(), 2, "saved and shown again: {got:?}");
    let mut saved: Vec<_> = crystals(&ann).iter().map(|c| c.position).collect();
    saved.sort_by(|a, b| a.0.total_cmp(&b.0));
    assert_eq!(saved, [(0.5, 64.0, 2.5), (3.5, 64.0, 2.5)]);
    ann.attack(ids[0]).await.unwrap();
    let got = ann.others_for(Duration::from_secs(2)).await.unwrap();
    let radii: Vec<f32> = got
        .iter()
        .filter_map(|o| match o {
            Other::Exploded { radius, .. } => Some(*radius),
            _ => None,
        })
        .collect();
    assert_eq!(
        radii,
        [6.0],
        "one explosion, the other only breaks: {got:?}"
    );
    assert!(crystals(&ann).is_empty());
    instance.shutdown().await;
}

#[tokio::test]
async fn an_arrow_sets_off_a_crystal_that_hurts_the_shooter() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("setblock 0 63 10 obsidian");
    instance.command("give Ann end_crystal 1");
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    // Out of reach of the hand of a player, so it is put there from near.
    ann.move_to(0.5, 63.0, 7.5).await.unwrap();
    ann.use_item_on([0, 63, 10], BlockFace::Up, 1)
        .await
        .unwrap();
    let got = ann.others_for(Duration::from_secs(1)).await.unwrap();
    assert_eq!(spawned(&got).len(), 1, "{got:?}");
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann bow 1");
    instance.command("give Ann arrow 1");
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    // South and a little up, as the arrow falls on the way.
    ann.use_item(InteractionHand::MainHand, (0.0, -3.0), 2)
        .await
        .unwrap();
    ann.seen_for(Duration::from_millis(1300)).await.unwrap();
    ann.dig(
        PlayerActionKind::ReleaseUseItem,
        [0, 0, 0],
        BlockFace::Down,
        0,
    )
    .await
    .unwrap();
    let got = ann.fought_for(Duration::from_secs(2)).await.unwrap();
    assert!(got.contains(&Fought::Exploded), "{got:?}");
    let hurt = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
    assert!(got.iter().any(hurt), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_columns_of_a_new_end_carry_crystals() {
    // The first column stands 42 blocks east of the middle.
    let worlds = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:end\"]\n\
        type = \"minecraft:the_end\"\ngenerator = \"vanilla:end\"\ngame-mode = \"creative\"\n\
        seed = \"12345\"\nspawn = [42.5, 110.0, 0.5]\n";
    let instance = start(worlds, "stone").await;
    let (mut client, _) = join(&instance, "Ann").await;
    let deadline = Instant::now() + Duration::from_mins(3);
    let shown = loop {
        assert!(Instant::now() < deadline, "no crystal on the column");
        seen(&mut client, 500).await;
        let near = |c: &ShownEntity| (c.position.0 - 42.5).abs() < 1.0;
        if let Some(found) = crystals(&client).into_iter().find(near) {
            break found;
        }
    };
    assert_eq!(
        (shown.position.0, shown.position.2),
        (42.5, 0.5),
        "{shown:?}"
    );
    // On its plate of bedrock, which vanilla shows by default.
    assert_eq!(shown.metadata.get(&SHOW_BOTTOM), None, "{shown:?}");
    instance.shutdown().await;
}
