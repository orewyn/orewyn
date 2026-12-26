//! Mobs move on `vanilla:physics`: a client sees one fall, land and walk where it is steered
//! (ADR i0206).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::building::{joined, start, world};
use orewyn::kernel::EntityOp;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn_shared::world::physics::Drive;
use uuid::Uuid;

/// The last place that a client was told of the only mob.
async fn last_place(client: &mut TestClient, ms: u64) -> (f64, f64, f64) {
    let seen = client.others_for(Duration::from_millis(ms)).await.unwrap();
    let place = seen.iter().rev().find_map(|o| match o {
        Other::Moved { position, .. } => Some(*position),
        _ => None,
    });
    place.unwrap_or_else(|| panic!("the mob did not move: {seen:?}"))
}

#[tokio::test]
async fn a_pig_falls_to_the_floor_and_walks_where_it_is_steered() {
    let config = world("creative", 0.5, None).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    );
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let uuid = Uuid::from_u128(206);
    instance.entity(EntityOp::Spawn {
        world: "orewyn:world".into(),
        uuid,
        kind: "pig".into(),
        data: 0,
        position: [3.5, 70.0, 0.5],
    });
    let (x, y, _) = last_place(&mut ann, 2_000).await;
    assert!((x - 3.5).abs() < 0.01 && (y - 63.0).abs() < 0.01, "{x} {y}");

    // A yaw of 0 looks south, towards positive z.
    let drive = Drive {
        ahead: 0.25,
        speed: 0.25,
        ..Drive::default()
    };
    instance.entity(EntityOp::Drive {
        uuid,
        yaw: 0.0,
        drive,
    });
    let (_, y, z) = last_place(&mut ann, 1_000).await;
    assert!(z > 2.0 && (y - 63.0).abs() < 0.01, "{y} {z}");
    instance.shutdown().await;
}
