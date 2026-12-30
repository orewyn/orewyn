//! `orewyn:player/use-item-on-block`: a plugin hears of an item used on a block only when the
//! block's own use took nothing (issue #3405).

use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use super::{FLOOR, ON_FLOOR, ann_with, at, give, said, use_on_floor};
use crate::common;
use common::building::state;

const OFF: &str = "lever[face=floor,powered=false]";
const ON: &str = "lever[face=floor,powered=true]";

#[tokio::test]
async fn the_block_is_used_first_and_a_sneak_passes_it_by() {
    let (instance, mut ann, _dir) = ann_with("test:item-on-block", "survival").await;
    instance.command(&format!("setblock 2 63 0 {OFF}"));
    ann.until(|p| at(&p.client, ON_FLOOR) == state(OFF)).await;
    give(&instance, &mut ann, "cobblestone").await;

    let face = BlockFace::Up;
    ann.client.use_item_on(ON_FLOOR, face, 1).await.unwrap();
    let told = ann.until_acked(1).await;
    ann.until(|p| at(&p.client, ON_FLOOR) == state(ON)).await;
    assert!(told.is_empty(), "{told:?}");

    ann.client.sneak(true).await.unwrap();
    ann.client.use_item_on(ON_FLOOR, face, 2).await.unwrap();
    let told = ann.until_acked(2).await;
    let told = said(&mut ann, told).await;
    assert_eq!(told, ["on minecraft:cobblestone minecraft:lever"]);
    assert_eq!(at(&ann.client, ON_FLOOR), state(ON));
    assert_eq!(ann.own.at(36).map(|s| s.count), Some(1));
    instance.shutdown().await;
}

#[tokio::test]
async fn an_item_that_no_plugin_stops_is_used_as_before() {
    let (instance, mut ann, _dir) = ann_with("test:item-on-block", "survival").await;
    assert_ne!(at(&ann.client, FLOOR), state("air"));
    give(&instance, &mut ann, "stone").await;
    let told = use_on_floor(&mut ann, 1).await;
    let told = said(&mut ann, told).await;
    assert!(told[0].starts_with("on minecraft:stone "), "{told:?}");
    ann.until(|p| at(&p.client, ON_FLOOR) == state("stone"))
        .await;
    instance.shutdown().await;
}
