//! A camel that a client rides sits down, gets up and dashes, and is hit as high as it is.

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    EntityDataValue, InteractionHand, Pose,
};
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::{
    START, appears, click, empty_hand, hold, refused, riders, saddle_and_mount, seen_at, summon,
    until_seen, world,
};
use crate::common::worlds::{join, next_seen, no_others_for};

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

/// Gets off, and goes out of the way of what flies at the camel.
async fn step_off(instance: &Instance, ann: &mut TestClient, camel: i32) {
    ann.sneak(true).await.unwrap();
    riders(ann, camel, 0).await;
    ann.sneak(false).await.unwrap();
    // Not by walking: a move that crosses the teleport of getting off counts for nothing.
    instance.command("tp Ann 0.5 63 5.5");
    while !matches!(next_seen(ann).await, Seen::Teleport { position, .. } if position.2 > 5.0) {}
}

/// Throws a snowball level to the east, which flies one and a half blocks above the floor.
async fn throw_over(bob: &mut TestClient) {
    hold(bob, "snowball").await;
    bob.use_item(InteractionHand::MainHand, (-90.0, 0.0), 1)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_snowball_passes_over_a_sitting_camel_and_hits_it_once_it_stands() {
    let (instance, mut ann) = world().await;
    let camel = summon(&instance, &mut ann, "camel").await;
    saddle_and_mount(&mut ann, camel, "saddle").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    appears(&mut bob, camel).await;
    hold(&mut ann, "paper").await;
    shows(&mut bob, camel, posed(Pose::Sitting)).await;
    step_off(&instance, &mut ann, camel).await;

    throw_over(&mut bob).await;
    let hurt = |o: &Other| matches!(o, Other::Damaged(id) if *id == camel);
    no_others_for(&mut bob, 1500, hurt).await;

    empty_hand(&mut ann).await;
    ann.move_to(START.0, START.1, START.2 + 1.5).await.unwrap();
    click(&mut ann, camel).await;
    riders(&mut ann, camel, 1).await;
    ann.push_forward(true).await.unwrap();
    shows(&mut bob, camel, posed(Pose::Standing)).await;
    ann.push_forward(false).await.unwrap();
    step_off(&instance, &mut ann, camel).await;

    throw_over(&mut bob).await;
    until_seen(&mut bob, |got| got.contains(&Other::Damaged(camel))).await;
    instance.shutdown().await;
}
