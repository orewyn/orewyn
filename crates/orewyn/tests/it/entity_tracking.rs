//! A client sees entities spawn, move, teleport, take a velocity, carry passengers and leave, at
//! vanilla's ranges and update rates (ADR 0665).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::only;
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::kernel::EntityOp;
use orewyn::tools::testclient::{Other, TestClient};
use uuid::Uuid;

const WORLD: &str = "orewyn:lobby";
/// A void world seen 10 chunks far, whose regions reach 2 chunks around a player.
const WORLDS: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [regions]\nsimulation-distance-chunks = 2\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 10\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"adventure\"\n";

async fn start() -> (Instance, TestClient) {
    let instance = common::plugins::start(&only("", ""), WORLDS).await;
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

async fn seen(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

fn spawn(instance: &Instance, number: u128, kind: &str, x: f64) -> Uuid {
    let uuid = Uuid::from_u128(number);
    instance.entity(EntityOp::Spawn {
        world: WORLD.into(),
        uuid,
        kind: kind.into(),
        data: 0,
        position: [x, 64.0, 0.5],
    });
    uuid
}

fn put(instance: &Instance, uuid: Uuid, x: f64) {
    instance.entity(EntityOp::Move {
        uuid,
        position: [x, 64.0, 0.5],
        rotation: [0.0; 2],
        on_ground: false,
    });
}

/// The entity ID that each UUID appeared with.
fn id_of(of: &[Other], uuid: Uuid) -> Option<i32> {
    of.iter().find_map(|o| match o {
        Other::Spawned { id, uuid: u, .. } if *u == uuid => Some(*id),
        _ => None,
    })
}

fn places(of: &[Other], entity: i32) -> Vec<f64> {
    of.iter()
        .filter_map(|o| match o {
            Other::Moved { id, position, .. } if *id == entity => Some(position.0),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn each_type_is_seen_as_far_as_vanilla_tracks_it() {
    let (instance, mut ann) = start().await;
    // An item is tracked 6 chunks far, a block display 10.
    let near = spawn(&instance, 1, "item", 95.5);
    let far = spawn(&instance, 2, "item", 98.5);
    let display = spawn(&instance, 3, "block_display", 140.5);
    let got = seen(&mut ann, 600).await;
    assert!(id_of(&got, near).is_some(), "{got:?}");
    assert!(id_of(&got, far).is_none(), "{got:?}");
    assert!(id_of(&got, display).is_some(), "{got:?}");

    put(&instance, far, 95.5);
    put(&instance, near, 98.5);
    let got = seen(&mut ann, 600).await;
    assert!(id_of(&got, far).is_some(), "{got:?}");
    assert!(
        got.iter().any(|o| matches!(o, Other::Removed(_))),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn an_item_updates_once_a_second_and_a_display_every_tick() {
    let (instance, mut ann) = start().await;
    let item = spawn(&instance, 1, "item", 2.5);
    let display = spawn(&instance, 2, "block_display", 2.5);
    let got = seen(&mut ann, 500).await;
    let (item_id, display_id) = (id_of(&got, item).unwrap(), id_of(&got, display).unwrap());

    let mut got = Vec::new();
    for step in 1..=20 {
        let x = 2.5 + f64::from(step) * 0.25;
        put(&instance, item, x);
        put(&instance, display, x);
        got.extend(seen(&mut ann, 100).await);
    }
    got.extend(seen(&mut ann, 1500).await);
    let (slow, fast) = (places(&got, item_id), places(&got, display_id));
    assert!((2..=4).contains(&slow.len()), "item: {slow:?}");
    assert!(fast.len() >= 15, "display: {fast:?}");
    assert_eq!(slow.last(), Some(&7.5));
    assert_eq!(fast.last(), Some(&7.5));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_client_sees_a_teleport_a_velocity_passengers_and_a_removal() {
    let (instance, mut ann) = start().await;
    let boat = spawn(&instance, 1, "oak_boat", 3.5);
    let rider = spawn(&instance, 2, "armor_stand", 3.5);
    let got = seen(&mut ann, 500).await;
    let (boat_id, rider_id) = (id_of(&got, boat).unwrap(), id_of(&got, rider).unwrap());

    put(&instance, boat, 40.5);
    let got = seen(&mut ann, 500).await;
    assert_eq!(places(&got, boat_id).last(), Some(&40.5), "{got:?}");

    instance.entity(EntityOp::Push {
        uuid: boat,
        velocity: [0.5, 0.0, 0.0],
    });
    let got = seen(&mut ann, 500).await;
    let pushed = got.iter().any(
        |o| matches!(o, Other::Velocity { id, velocity } if *id == boat_id && velocity.0 > 0.49),
    );
    assert!(pushed, "{got:?}");

    instance.entity(EntityOp::Ride {
        rider,
        vehicle: Some(boat),
    });
    let seated = Other::Passengers {
        vehicle: boat_id,
        riders: vec![rider_id],
    };
    let got = seen(&mut ann, 500).await;
    assert!(got.contains(&seated), "{got:?}");

    // Who joins later hears of the ride after both entities.
    let (mut bob, _) = join(&instance, "Bob").await;
    let got = seen(&mut bob, 800).await;
    let at = |wanted: &dyn Fn(&Other) -> bool| got.iter().position(wanted);
    let both = at(&|o| matches!(o, Other::Spawned { uuid, .. } if *uuid == rider));
    let ride = at(&|o| *o == seated);
    assert!(both.is_some() && ride > both, "{got:?}");

    instance.entity(EntityOp::Remove { uuid: boat });
    let got = seen(&mut ann, 500).await;
    let gone = got
        .iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&boat_id)));
    assert!(gone, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_entity_that_leaves_its_region_is_seen_without_a_gap() {
    let (instance, mut ann) = start().await;
    let stand = spawn(&instance, 1, "armor_stand", 4.5);
    let id = id_of(&seen(&mut ann, 500).await, stand).unwrap();
    let mut got = Vec::new();
    // From inside the region of the player, 2 chunks around them, to far outside it.
    for step in 1..=12 {
        put(&instance, stand, 4.5 + f64::from(step) * 7.0);
        got.extend(seen(&mut ann, 200).await);
    }
    assert_eq!(places(&got, id).last(), Some(&88.5), "{got:?}");
    let gap = got
        .iter()
        .any(|o| matches!(o, Other::Removed(_) | Other::Spawned { .. }));
    assert!(!gap, "{got:?}");
    instance.shutdown().await;
}
