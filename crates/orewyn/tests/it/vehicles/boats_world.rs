//! What the world does to a boat: fire breaks it, a mob gets in, a player pushes it, a
//! hopper fills its chest, a lead ties it and a plugin hears of it (issue #1398).

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{BlockFace, InteractionHand};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::boats::riders;
use crate::common::building::{HOTBAR, item, joined, world};
use crate::common::clock::ticks_pass;
use crate::common::inventory::{Player, some};
use crate::common::plugins;
use crate::common::scene::{self, In};
use crate::common::worlds::{TWO_WORLDS, join, others_until};
use crate::minecarts::{open, others, removed, spawned};

/// A creative world with Ann in it.
async fn creative() -> (Instance, TestClient) {
    let instance = scene::start(&world("creative", 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

/// A boat on the stone floor at x = 3, z = 0, set down by a command of the client.
async fn set_on_land(ann: &mut TestClient, kind: &str) -> (i32, (f64, f64, f64)) {
    ann.set_creative_slot(HOTBAR, item(kind)).await.unwrap();
    ann.use_item_on([3, 62, 0], BlockFace::Up, 1).await.unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, 30.0), 2)
        .await
        .unwrap();
    let got = others_until(ann, |got| !spawned(got).is_empty()).await;
    let [boat] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    boat
}

fn block([x, y, z]: [f64; 3]) -> [i32; 3] {
    #[allow(clippy::cast_possible_truncation, reason = "a block coordinate")]
    [x.floor() as i32, y.floor() as i32, z.floor() as i32]
}

#[tokio::test]
async fn fire_breaks_a_boat() {
    let (instance, mut ann) = creative().await;
    let (boat, at) = set_on_land(&mut ann, "oak_boat").await;
    let [x, y, z] = block([at.0, at.1, at.2]);
    scene::block(&instance, [x, y, z], "minecraft:fire");
    others_until(&mut ann, |got| removed(got, boat)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mob_that_fits_gets_into_a_boat() {
    let (instance, mut ann) = creative().await;
    let (boat, at) = set_on_land(&mut ann, "oak_boat").await;
    scene::summon(&instance, "pig", [at.0, at.1, at.2], "");
    let got = others_until(&mut ann, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Passengers { vehicle, .. } if *vehicle == boat))
    })
    .await;
    let pig = spawned(&got)[0].0;
    assert_eq!(riders(&got, boat), Some(vec![pig]), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_walks_into_a_boat_pushes_it() {
    let (instance, mut ann) = creative().await;
    let (boat, at) = set_on_land(&mut ann, "oak_boat").await;
    others(&mut ann, 1000).await;
    scene::teleport(&instance, "Ann", [at.0 - 0.5, at.1, at.2]);
    let got = others_until(&mut ann, |got| {
        got.iter().any(
            |o| matches!(o, Other::Moved { id, position, .. } if *id == boat && position.0 > at.0 + 0.01),
        )
    })
    .await;
    assert!(!removed(&got, boat), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lead_ties_a_boat_to_its_holder() {
    let (instance, mut ann) = creative().await;
    let (boat, _) = set_on_land(&mut ann, "oak_boat").await;
    ann.set_creative_slot(HOTBAR, item("lead")).await.unwrap();
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Linked { source, .. } if *source == boat))
    })
    .await;
    assert!(
        !got.iter().any(|o| matches!(o, Other::Passengers { .. })),
        "the lead does not get in: {got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hopper_fills_a_chest_boat() {
    let (instance, mut ann) = creative().await;
    let (boat, at) = set_on_land(&mut ann, "oak_chest_boat").await;
    let [x, y, z] = block([at.0, at.1, at.2]);
    let hopper = "minecraft:hopper{Items:[{Slot:0b,id:\"minecraft:apple\",count:1}]}";
    scene::block(&instance, [x, y + 1, z], hopper);
    others(&mut ann, 1500).await;
    ann.sneak(true).await.unwrap();
    let mut ann = Player::new(ann);
    open(&mut ann, boat).await;
    ann.until(|p| p.screen().at(0) == some("apple", 1)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_of_a_boat() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    // A boat needs physics to be set down, and something to stand on.
    let worlds = TWO_WORLDS.replace(
        "spawn = [0.5, 64.0, 0.5]\n",
        "spawn = [0.5, 64.0, 0.5]\nphysics = \"vanilla:physics\"\n",
    );
    let instance = plugins::start(&dir, &worlds).await;
    // The plugin reports to the second player who joins.
    let (_bob, _) = join(&instance, "Bob").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    scene::gamemode(&instance, "Ann", "creative");
    let lobby = In(&instance, "orewyn:lobby");
    scene::fill(&lobby, [0, 63, 0], [4, 63, 0], "stone");
    ticks_pass(&instance, 2).await;
    ann.set_creative_slot(HOTBAR, item("oak_boat"))
        .await
        .unwrap();
    ann.use_item(InteractionHand::MainHand, (-90.0, 45.0), 1)
        .await
        .unwrap();
    loop {
        match ann.next_seen(Duration::from_secs(10)).await.unwrap() {
            Some(Seen::Message(m)) if m.contains("entity-spawned oak_boat") => break,
            Some(_) => {}
            None => panic!("no word of the boat"),
        }
    }
    instance.shutdown().await;
}
