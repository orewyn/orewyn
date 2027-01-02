//! A mount that its rider rides off a cliff is hurt by the fall, and so is the rider.

use crate::common::scene;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use super::{appears, saddle_and_mount, until_seen, world};
use crate::common::mobs::health_of;
use crate::common::worlds::{entity_kind, join, others_until, until};

#[tokio::test]
async fn a_horse_ridden_off_a_cliff_is_hurt_and_so_is_its_rider() {
    let (instance, mut ann) = world().await;
    scene::fill(&instance, [0, 72, -1], [4, 72, 1], "stone");
    scene::teleport(&instance, "Ann", [1.5, 73.0, 0.5]);
    scene::summon(&instance, "horse", [3.5, 73.0, 0.5], "{}");
    let kind = entity_kind("horse");
    let spawned = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
    };
    let horse = spawned(&others_until(&mut ann, |got| spawned(got).is_some()).await).unwrap();
    saddle_and_mount(&mut ann, horse, "saddle").await;
    scene::gamemode(&instance, "Ann", "survival");
    let (mut bob, _) = join(&instance, "Bob").await;
    appears(&mut bob, horse).await;

    // Over the edge at x 5, then 10 blocks down to the floor.
    for x in [3.9, 4.3, 4.7, 5.1, 5.5, 6.0] {
        ann.move_vehicle((x, 73.0, 0.5), -90.0).await.unwrap();
    }
    for y in (63..73).rev() {
        ann.move_vehicle((6.0, f64::from(y), 0.5), -90.0)
            .await
            .unwrap();
    }

    // 10 blocks less the 3 that are safe, of the horse's 10 and the player's 20.
    until_seen(&mut bob, |got| health_of(got, horse) == Some(3.0)).await;
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let hurt = Fought::Health(13.0);
    let got = until(&mut ann, read, |got| got.contains(&hurt)).await;
    assert!(got.contains(&hurt), "{got:?}");
    instance.shutdown().await;
}
