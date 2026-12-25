//! A client puts a boat on water, sits in it, rows, gets out, and breaks it (issue #1263).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    ContainerInput, EntityDataValue, InteractionHand,
};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{HOTBAR, item, joined, start, world};
use crate::common::inventory::{Player, some};
use crate::common::worlds::{join, next_seen, others_until, seen};
use crate::minecarts::{others, removed, spawned};

/// Looking east and down at the pool from the shore.
const AT_THE_WATER: (f32, f32) = (-90.0, 35.0);

/// A stone shore west of x = 2 and a pool east of it, one block deep.
async fn pool(instance: &Instance, client: &mut TestClient) {
    instance.command("fill 2 62 -4 14 62 4 minecraft:water");
    others(client, 500).await;
}

/// Puts `kind` on the water in front of the player and returns its entity ID and place.
async fn set_on_water(ann: &mut TestClient, kind: &str) -> (i32, (f64, f64, f64)) {
    ann.set_creative_slot(HOTBAR, item(kind)).await.unwrap();
    ann.use_item(InteractionHand::MainHand, AT_THE_WATER, 1)
        .await
        .unwrap();
    let got = others_until(ann, |got| !spawned(got).is_empty()).await;
    let [boat] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    boat
}

fn riders(got: &[Other], boat: i32) -> Option<Vec<i32>> {
    got.iter().rev().find_map(|o| match o {
        Other::Passengers { vehicle, riders } if *vehicle == boat => Some(riders.clone()),
        _ => None,
    })
}

/// The last value of the left paddle that the client was told of.
fn left_paddle(got: &[Other], boat: i32) -> Option<bool> {
    got.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == boat => {
            values.iter().find_map(|(index, v)| match v {
                EntityDataValue::Boolean { value } if *index == 11 => Some(*value),
                _ => None,
            })
        }
        _ => None,
    })
}

#[tokio::test]
async fn two_players_sit_in_a_boat_row_it_and_get_out_beside_it() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    pool(&instance, &mut ann).await;
    let (boat, at) = set_on_water(&mut ann, "oak_boat").await;
    assert!(at.0 > 2.0 && (62.0..63.0).contains(&at.1), "{at:?}");
    let got = others_until(&mut bob, |got| spawned(got).iter().any(|s| s.0 == boat)).await;
    assert!(spawned(&got).iter().any(|s| s.0 == boat), "{got:?}");

    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| riders(got, boat).is_some()).await;
    let ann_alone = riders(&got, boat).unwrap();
    assert_eq!(ann_alone.len(), 1, "{got:?}");
    bob.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| riders(got, boat).is_some()).await;
    let both = riders(&got, boat).unwrap();
    assert_eq!(both.len(), 2, "{got:?}");
    assert_eq!(both[0], ann_alone[0], "who sat first steers");
    let got = others_until(&mut bob, |got| {
        riders(got, boat).is_some_and(|r| r.len() == 2)
    })
    .await;
    assert_eq!(riders(&got, boat).map(|r| r.len()), Some(2), "{got:?}");

    // Ann rows east; Bob sees the paddles and the boat.
    ann.paddle(true, true).await.unwrap();
    ann.move_vehicle((at.0 + 1.0, at.1, at.2), -90.0)
        .await
        .unwrap();
    let got = others_until(&mut bob, |got| {
        left_paddle(got, boat) == Some(true)
            && got
                .iter()
                .any(|o| matches!(o, Other::Moved { id, .. } if *id == boat))
    })
    .await;
    assert_eq!(left_paddle(&got, boat), Some(true), "{got:?}");

    // Looking west at the shore, Ann gets out onto it.
    ann.move_vehicle((3.0, at.1, 0.5), -90.0).await.unwrap();
    others(&mut ann, 300).await;
    ann.look(90.0, 0.0).await.unwrap();
    others(&mut ann, 300).await;
    ann.sneak(true).await.unwrap();
    let off = loop {
        if let Seen::Teleport { position, .. } = next_seen(&mut ann).await {
            break position;
        }
    };
    assert!(off.0 < 2.0 && (off.1 - 63.0).abs() < 0.01, "{off:?}");
    let got = others_until(&mut bob, |got| {
        riders(got, boat).is_some_and(|r| r.len() == 1)
    })
    .await;
    assert_eq!(riders(&got, boat).map(|r| r.len()), Some(1), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_boat_moved_faster_than_vanilla_allows_is_set_back() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    pool(&instance, &mut ann).await;
    let (boat, at) = set_on_water(&mut ann, "bamboo_raft").await;
    ann.use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    others_until(&mut ann, |got| riders(got, boat).is_some()).await;
    ann.move_vehicle((at.0 + 40.0, at.1, at.2), -90.0)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| {
        got.iter().any(|o| matches!(o, Other::VehicleMoved(_)))
    })
    .await;
    let back = got.iter().find_map(|o| match o {
        Other::VehicleMoved(p) => Some(*p),
        _ => None,
    });
    assert!(back.is_some_and(|p| (p.0 - at.0).abs() < 0.5), "{got:?}");
    // Into the stone shore is no way either.
    ann.move_vehicle((0.5, at.1 - 0.5, at.2), 90.0)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| {
        got.iter().any(|o| matches!(o, Other::VehicleMoved(_)))
    })
    .await;
    assert!(
        got.iter().any(|o| matches!(o, Other::VehicleMoved(_))),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn enough_hits_break_a_boat_into_its_item() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    pool(&instance, &mut ann).await;
    instance.command("give Ann minecraft:spruce_boat");
    others(&mut ann, 300).await;
    ann.use_item(InteractionHand::MainHand, AT_THE_WATER, 1)
        .await
        .unwrap();
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let boat = spawned(&got)[0].0;
    let mut got = Vec::new();
    for _ in 0..20 {
        ann.attack(boat).await.unwrap();
        got.extend(others(&mut ann, 300).await);
        if removed(&got, boat) {
            break;
        }
    }
    got.extend(others(&mut ann, 500).await);
    assert!(removed(&got, boat), "{got:?}");
    assert_eq!(spawned(&got).len(), 1, "its item: {got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_chest_boat_keeps_its_items_over_a_restart_and_spills_them() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("creative", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    pool(&instance, &mut ann).await;
    let (boat, at) = set_on_water(&mut ann, "oak_chest_boat").await;
    ann.set_creative_slot(HOTBAR + 1, item("apple"))
        .await
        .unwrap();
    // Sneaking opens the chest instead of getting in.
    ann.sneak(true).await.unwrap();
    let mut ann = Player::new(ann);
    ann.client
        .use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    assert_eq!(ann.screen().size, 63, "{:?}", ann.screen());
    ann.click(ann.window(), 55, 0, ContainerInput::QuickMove)
        .await;
    ann.until(|p| p.screen().at(0) == some("apple", 1)).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = others_until(&mut ann, |got| !spawned(got).is_empty()).await;
    let [(boat, after)] = spawned(&got)[..] else {
        panic!("{got:?}");
    };
    assert!((after.0 - at.0).abs() < 0.2, "{after:?} {at:?}");
    ann.sneak(true).await.unwrap();
    let mut ann = Player::new(ann);
    ann.client
        .use_entity(boat, InteractionHand::MainHand)
        .await
        .unwrap();
    ann.until(|p| p.open.is_some()).await;
    assert_eq!(ann.screen().at(0), some("apple", 1));
    ann.close().await;

    ann.client.sneak(false).await.unwrap();
    seen(&mut ann.client, 200).await;
    ann.client.attack(boat).await.unwrap();
    let got = others_until(&mut ann.client, |got| {
        removed(got, boat) && !spawned(got).is_empty()
    })
    .await;
    // In creative the boat leaves no item, but what it held falls out.
    assert!(removed(&got, boat), "{got:?}");
    assert_eq!(spawned(&got).len(), 1, "{got:?}");
    instance.shutdown().await;
}
