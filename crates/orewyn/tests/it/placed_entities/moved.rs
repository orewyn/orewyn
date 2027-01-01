//! Currents, pistons and minecarts move an armour stand, as in vanilla (issue #3628).

use std::time::Duration;

use orewyn::tools::testclient::TestClient;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use super::stands::{Scene, scene_on};
use crate::common::building::{item, world};
use crate::common::clock::{InGame, hurry};
use crate::common::scene as arranged;
use crate::common::worlds::{entity_kind, stays};

/// Where the client shows the entity `name`.
fn at(client: &TestClient, name: &str) -> Option<(f64, f64, f64)> {
    let kind = entity_kind(name);
    client
        .entities()
        .find(|e| e.kind == kind)
        .map(|e| e.position)
}

/// Reads until the client shows `name` where `wanted` says.
async fn moves(client: &mut TestClient, name: &str, wanted: impl Fn(f64, f64) -> bool) {
    let there = |c: &TestClient| at(c, name).is_some_and(|(x, y, _)| wanted(x, y));
    for _ in 0..100 {
        if there(client) {
            return;
        }
        client.others_in(Duration::from_millis(100)).await.unwrap();
    }
    panic!("{name} is at {:?}", at(client, name));
}

/// A stand on a stone at (0, 63, 2), where the scene plugin arranges the rest.
async fn placed() -> Scene {
    hurry();
    let config = world("survival", 0.5, None);
    let instance = arranged::start(&config, "stone").await;
    scene_on(instance, "armor_stand").await.0
}

/// The stand is at x = 0.5 and y = 64, on a stone.
async fn stands_still(s: &mut Scene) {
    stays(&mut s.bob.client, 300, |c| {
        at(c, "armor_stand").is_some_and(|(x, y, _)| (x - 0.5).abs() < 0.01 && y > 63.9)
    })
    .await;
}

#[tokio::test]
async fn a_stream_carries_it() {
    let mut s = placed().await;
    // A channel to the east, with its source just west of the stand.
    arranged::fill(&s.instance, [-2, 63, 1], [6, 64, 3], "stone");
    arranged::fill(&s.instance, [-1, 64, 2], [6, 64, 2], "air");
    stands_still(&mut s).await;
    arranged::block(&s.instance, [-1, 64, 2], "water");
    moves(&mut s.bob.client, "armor_stand", |x, _| x > 2.5).await;
    s.instance.shutdown().await;
}

#[tokio::test]
async fn a_piston_pushes_it() {
    let mut s = placed().await;
    stands_still(&mut s).await;
    arranged::fill(&s.instance, [1, 63, 2], [2, 63, 2], "stone");
    arranged::block(&s.instance, [-1, 64, 2], "piston[facing=east]");
    arranged::block(&s.instance, [-2, 64, 2], "redstone_block");
    // The head ends at x = 1, and the stand is half a block wide.
    moves(&mut s.bob.client, "armor_stand", |x, y| {
        (x - 1.26).abs() < 0.05 && y > 63.9
    })
    .await;
    s.instance.shutdown().await;
}

#[tokio::test]
async fn slime_on_a_piston_throws_it() {
    let mut s = placed().await;
    stands_still(&mut s).await;
    arranged::fill(&s.instance, [1, 63, 2], [8, 63, 2], "stone");
    arranged::block(&s.instance, [-1, 64, 2], "slime_block");
    arranged::block(&s.instance, [-2, 64, 2], "piston[facing=east]");
    arranged::block(&s.instance, [-3, 64, 2], "redstone_block");
    // The piston alone would leave it before x = 1.3.
    moves(&mut s.bob.client, "armor_stand", |x, _| x > 2.0).await;
    s.instance.shutdown().await;
}

#[tokio::test]
async fn it_and_an_empty_minecart_part() {
    let mut s = placed().await;
    stands_still(&mut s).await;
    // A piston leaves the stand near the west side of the block at x = 1.
    arranged::fill(&s.instance, [1, 63, 2], [4, 63, 2], "stone");
    arranged::block(&s.instance, [-1, 64, 2], "piston[facing=east]");
    arranged::block(&s.instance, [-2, 64, 2], "redstone_block");
    let pushed = |x: f64, _| (x - 1.26).abs() < 0.05;
    moves(&mut s.bob.client, "armor_stand", pushed).await;
    // A minecart on a rail there is near enough to it.
    arranged::fill(&s.instance, [1, 64, 2], [4, 64, 2], "rail[shape=east_west]");
    arranged::give(&s.instance, "Ann", "minecart", 1);
    s.ann.until(|a| a.own.total(item("minecart")) == 1).await;
    let ann = &mut s.ann.client;
    ann.use_item_on([1, 64, 2], BlockFace::Up, 2).await.unwrap();
    // The stand goes back until it meets the head of the piston, which is at x = 1.
    moves(&mut s.bob.client, "armor_stand", |x, _| x < 1.255).await;
    moves(&mut s.bob.client, "minecart", |x, _| x > 1.51).await;
    s.instance.shutdown().await;
}
