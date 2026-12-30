//! `orewyn:player/use-item-on-block`: a plugin hears of an item used on a block only when the
//! block's own use took nothing (issue #3405).

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use super::{FLOOR, ON_FLOOR, at, give, said, use_on_floor};
use crate::common;
use common::building::state;
use common::building::{standing, start_plugins, state_of, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;

/// Ann in survival, with the plugin of these tests. She has stood a while, so that the
/// first item that she is given reaches her.
async fn ann() -> (Instance, Player, plugins::Dir) {
    let dir = only("test:item-on-block");
    common::logs::capture();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = standing(&instance, "Ann", 500).await;
    ann.until(|p| at(&p.client, FLOOR).is_some()).await;
    (instance, ann, dir)
}

const OFF: &str = "lever[face=floor,powered=false]";
const ON: &str = "lever[face=floor,powered=true]";

#[tokio::test]
async fn the_block_is_used_first_and_a_sneak_passes_it_by() {
    let (instance, mut ann, _dir) = ann().await;
    instance.command(&format!("setblock 2 63 0 {OFF}"));
    ann.until(|p| at(&p.client, ON_FLOOR) == state_of(OFF))
        .await;
    give(&instance, &mut ann, "stick").await;

    let face = BlockFace::Up;
    ann.client.use_item_on(ON_FLOOR, face, 1).await.unwrap();
    let told = ann.until_acked(1).await;
    ann.until(|p| at(&p.client, ON_FLOOR) == state_of(ON)).await;
    assert!(told.is_empty(), "{told:?}");

    ann.client.sneak(true).await.unwrap();
    ann.client.use_item_on(ON_FLOOR, face, 2).await.unwrap();
    let told = ann.until_acked(2).await;
    let told = said(&mut ann, told).await;
    assert_eq!(told, ["on minecraft:stick minecraft:lever"]);
    assert_eq!(at(&ann.client, ON_FLOOR), state_of(ON));
    assert_eq!(ann.own.at(36).map(|s| s.count), Some(1));
    instance.shutdown().await;
}

#[tokio::test]
async fn an_item_that_no_plugin_stops_is_used_as_before() {
    let (instance, mut ann, _dir) = ann().await;
    assert_ne!(at(&ann.client, FLOOR), state("air"));
    give(&instance, &mut ann, "stone").await;
    let told = use_on_floor(&mut ann, 1).await;
    let told = said(&mut ann, told).await;
    assert!(told[0].starts_with("on minecraft:stone "), "{told:?}");
    ann.until(|p| at(&p.client, ON_FLOOR) == state("stone"))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_use_places_nothing() {
    let (instance, mut ann, _dir) = ann().await;
    give(&instance, &mut ann, "cobblestone").await;
    use_on_floor(&mut ann, 1).await;
    ann.stays(300, |p| at(&p.client, ON_FLOOR) == state("air"))
        .await;
    assert_eq!(ann.own.at(36), some("cobblestone", 1));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_taken_use_costs_what_the_plugin_says() {
    let (instance, mut ann, _dir) = ann().await;
    for (sequence, name) in [(1, "honeycomb"), (2, "iron_axe")] {
        instance.command("clear Ann");
        ann.until(|p| p.own.at(36).is_none()).await;
        give(&instance, &mut ann, name).await;
        use_on_floor(&mut ann, sequence).await;
        match name {
            "honeycomb" => ann.until(|p| p.own.at(36).is_none()).await,
            _ => {
                let worn = |p: &Player| p.own.at(36).is_some_and(|s| s.damage == 1);
                ann.until(worn).await;
            }
        }
        assert_eq!(at(&ann.client, ON_FLOOR), state("air"), "{name}");
    }
    instance.shutdown().await;
}
