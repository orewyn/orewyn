//! Mobs move on `vanilla:physics`: a client sees one fall, land and walk where it is steered
//! (ADR-0274).

use crate::common;

use common::building::{joined, start, world};
use common::worlds::{others_nothing_for, others_until};
use orewyn::kernel::EntityOp;
use orewyn::tools::testclient::{Other, TestClient};
use orewyn_shared::world::physics::Drive;
use uuid::Uuid;

/// The last place that `seen` moves the only mob to.
fn last_place(seen: &[Other]) -> Option<(f64, f64, f64)> {
    seen.iter().rev().find_map(|o| match o {
        Other::Moved { position, .. } => Some(*position),
        _ => None,
    })
}

/// Reads until the last place of the mob is one that is `wanted`, and returns what was seen.
async fn moves(client: &mut TestClient, wanted: impl Fn(f64, f64) -> bool) -> Vec<Other> {
    others_until(client, |got| {
        last_place(got).is_some_and(|(_, y, z)| wanted(y, z))
    })
    .await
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
    let on_floor = |y: f64| (y - 63.0).abs() < 0.01;
    let mut seen = moves(&mut ann, |y, _| on_floor(y)).await;
    // It lands there, and falls no further.
    let sinks = |o: &Other| matches!(o, Other::Moved { position, .. } if !on_floor(position.1));
    seen.extend(others_nothing_for(&mut ann, 500, sinks).await);
    let (x, y, _) = last_place(&seen).expect("the mob moved");
    assert!((x - 3.5).abs() < 0.01 && on_floor(y), "{x} {y}");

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
    let seen = moves(&mut ann, |y, z| z > 2.0 && on_floor(y)).await;
    let (_, y, z) = last_place(&seen).expect("the mob moved");
    assert!(z > 2.0 && on_floor(y), "{y} {z}");
    instance.shutdown().await;
}
