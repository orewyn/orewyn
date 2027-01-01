//! `interact`: one call for each hand of a click, with what was hit; a cancel stops it.

use crate::common::clock::hurry;
use crate::common::scene;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};

use super::{PLATE, quiet, shows, start, told};
use crate::common::building::{dig, joined};
use crate::common::inventory::{Player, some};

const FLOOR: [i32; 3] = [2, 62, 0];

/// The `count` messages of Ann's clicks, after which she is told nothing more.
async fn clicks(ann: &mut Player, count: usize) -> Vec<String> {
    let got = told(ann, |_, said| said.len() >= count).await;
    quiet(ann).await;
    got
}

#[tokio::test]
async fn each_click_is_told_once_for_each_hand() {
    hurry();
    let (instance, _dir) = start("test:interact", "survival", None).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::give(&instance, "Ann", "stick", 1);
    ann.until(|p| p.own.at(36) == some("stick", 1)).await;

    ann.client.swing().await.unwrap();
    assert_eq!(clicks(&mut ann, 1).await, ["LeftClickAir main stick - -"]);

    // East and down, at the top of the floor two blocks away.
    ann.client.look(-90.0, 39.0).await.unwrap();

    dig(
        &mut ann.client,
        PlayerActionKind::StartDestroyBlock,
        FLOOR,
        1,
    )
    .await;
    let got = clicks(&mut ann, 1).await;
    assert_eq!(got, ["LeftClickBlock main stick stone point"]);

    // The client sends both for one click on a block that does nothing with the item.
    let client = &mut ann.client;
    client.use_item_on(FLOOR, BlockFace::Up, 2).await.unwrap();
    let hand = InteractionHand::MainHand;
    client.use_item(hand, (0.0, 0.0), 3).await.unwrap();
    client.use_item_on(FLOOR, BlockFace::Up, 4).await.unwrap();
    let got = clicks(&mut ann, 2).await;
    assert_eq!(got.len(), 2, "one for each click: {got:?}");
    assert!(
        got.iter()
            .all(|m| m == "RightClickBlock main stick stone point")
    );

    let client = &mut ann.client;
    client.use_item(hand, (0.0, -30.0), 5).await.unwrap();
    assert_eq!(clicks(&mut ann, 1).await, ["RightClickAir main stick - -"]);

    scene::block(&instance, [3, 63, 2], "stone_pressure_plate");
    ann.until(|p| shows(p, PLATE, "stone_pressure_plate")).await;
    ann.client.move_to(3.5, 63.0, 2.5).await.unwrap();
    let got = clicks(&mut ann, 1).await;
    assert_eq!(got, ["StepOn - - stone_pressure_plate -"]);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_interaction_leaves_the_block() {
    for (item, left) in [("stick", "air"), ("blaze_rod", "stone")] {
        let (instance, _dir) = start("test:interact", "creative", None).await;
        let mut ann = Player::new(joined(&instance, "Ann").await);
        ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
        scene::stack(&instance, "Ann", item);
        ann.until(|p| p.own.at(36) == some(item, 1)).await;
        dig(
            &mut ann.client,
            PlayerActionKind::StartDestroyBlock,
            FLOOR,
            1,
        )
        .await;
        ann.until_acked(1).await;
        assert!(shows(&ann, FLOOR, left), "{item}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_cancelled_click_on_a_block_also_stops_the_use_that_follows_it() {
    let (instance, _dir) = start("test:interact", "survival", None).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::give(&instance, "Ann", "ender_pearl", 4);
    ann.until(|p| p.own.at(36) == some("ender_pearl", 4)).await;

    let hand = InteractionHand::MainHand;
    let client = &mut ann.client;
    client.use_item_on(FLOOR, BlockFace::Up, 1).await.unwrap();
    client.use_item(hand, (0.0, 0.0), 2).await.unwrap();
    ann.until_acked(2).await;
    assert_eq!(ann.own.at(36), some("ender_pearl", 4), "not thrown");

    // In the air there is no click on a block to refuse.
    ann.client.use_item(hand, (0.0, -30.0), 3).await.unwrap();
    ann.until(|p| p.own.at(36) == some("ender_pearl", 3)).await;
    instance.shutdown().await;
}
