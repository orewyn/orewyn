//! A camel that a client rides sits down, gets up and dashes.

use orewyn::tools::testclient::protocol::generated::types::{EntityDataValue, Pose};
use orewyn::tools::testclient::{Other, TestClient};

use super::{
    START, appears, empty_hand, hold, refused, saddle_and_mount, seen_at, summon, until_seen, world,
};
use crate::common::worlds::join;

/// The data of an entity that says its pose, and that of a camel that says it dashes.
const POSE: u8 = 6;
const DASH: u8 = 19;

async fn shows(watcher: &mut TestClient, camel: i32, value: (u8, EntityDataValue)) {
    until_seen(watcher, |got| {
        got.iter().any(|o| {
            matches!(o, Other::Described { id, values } if *id == camel && values.contains(&value))
        })
    })
    .await;
}

fn posed(value: Pose) -> (u8, EntityDataValue) {
    (POSE, EntityDataValue::Pose { value })
}

#[tokio::test]
async fn a_camel_sits_gets_up_when_pushed_and_dashes_with_the_jump_key() {
    let (instance, mut ann) = world().await;
    let camel = summon(&instance, &mut ann, "camel").await;
    saddle_and_mount(&mut ann, camel, "saddle").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    appears(&mut bob, camel).await;

    hold(&mut ann, "paper").await;
    shows(&mut bob, camel, posed(Pose::Sitting)).await;
    let back = refused(&mut ann, (START.0 + 1.0, START.1, START.2)).await;
    assert!((back.0 - START.0).abs() < 0.01, "{back:?}");
    ann.move_vehicle(back, -90.0).await.unwrap();

    empty_hand(&mut ann).await;
    ann.push_forward(true).await.unwrap();
    shows(&mut bob, camel, posed(Pose::Standing)).await;
    ann.push_forward(false).await.unwrap();

    // Farther than it walks at once.
    let far = (START.0 + 8.0, START.1, START.2);
    let back = refused(&mut ann, far).await;
    ann.move_vehicle(back, -90.0).await.unwrap();
    ann.ride_jump(100).await.unwrap();
    shows(
        &mut bob,
        camel,
        (DASH, EntityDataValue::Boolean { value: true }),
    )
    .await;
    ann.move_vehicle(far, -90.0).await.unwrap();
    seen_at(&mut bob, camel, far).await;
    instance.shutdown().await;
}
