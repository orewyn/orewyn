//! `allow-flight` for what a player steers (issue #3718).

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{KeptAlive, Other, TestClient};

use super::{START, click, hold, riders, saddle_and_mount, summon, world};
use crate::common::worlds::{entity_kind, others_until};

/// Steers the vehicle up, then level, and returns why the rider was sent away, if they were.
/// A boat may float for 160 ticks, so the wait is longer than that.
async fn hovers(client: &mut TestClient, up: f64) -> Option<String> {
    let high = (START.0, START.1 + up, START.2);
    client.move_vehicle(high, -90.0).await.unwrap();
    let level = (high.0 + 0.1, high.1, high.2);
    client.move_vehicle(level, -90.0).await.unwrap();
    match client
        .keep_alive_for(Duration::from_secs(12), true)
        .await
        .unwrap()
    {
        KeptAlive::Disconnected(why) => Some(why),
        KeptAlive::Open(_) => None,
    }
}

/// Places a boat on the floor in front of Ann, and gives its entity ID.
async fn place_boat(ann: &mut TestClient) -> i32 {
    hold(ann, "oak_boat").await;
    ann.use_item(InteractionHand::MainHand, (-90.0, 45.0), 1)
        .await
        .unwrap();
    let kind = entity_kind("oak_boat");
    let placed = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
    };
    placed(&others_until(ann, |got| placed(got).is_some()).await).unwrap()
}

#[tokio::test]
async fn a_rider_who_holds_a_horse_in_the_air_is_kicked() {
    let (instance, mut ann) = world().await;
    let horse = summon(&instance, &mut ann, "horse").await;
    saddle_and_mount(&mut ann, horse, "saddle").await;
    assert_eq!(
        hovers(&mut ann, 2.0).await.as_deref(),
        Some("multiplayer.disconnect.flying")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_rower_who_holds_a_boat_in_the_air_is_kicked() {
    let (instance, mut ann) = world().await;
    let boat = place_boat(&mut ann).await;
    click(&mut ann, boat).await;
    riders(&mut ann, boat, 1).await;
    assert_eq!(
        hovers(&mut ann, 3.0).await.as_deref(),
        Some("multiplayer.disconnect.flying")
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_mount_that_flies_may_hang_in_the_air() {
    let (instance, mut ann) = world().await;
    let ghast = summon(&instance, &mut ann, "happy_ghast").await;
    saddle_and_mount(&mut ann, ghast, "green_harness").await;
    assert_eq!(hovers(&mut ann, 5.0).await, None);
    instance.shutdown().await;
}
