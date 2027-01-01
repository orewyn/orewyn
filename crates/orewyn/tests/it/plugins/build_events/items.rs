//! `orewyn:player/use-item-on-block`: a plugin hears of an item used on a block only when the
//! block's own use took nothing (issue #3405).

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::BlockFace;

use super::{FLOOR, ON_FLOOR, at, said, use_on_floor};
use crate::common;
use common::building::state;
use common::building::{standing, start_plugins, state_of, world};
use common::clients::only_in;
use common::inventory::{Player, some};
use common::plugins;
use common::scene;

/// Ann in survival, with the plugin of these tests. She has stood a while, so that the
/// first item that she is given reaches her.
async fn ann() -> (Instance, Player, plugins::Dir) {
    let packages = plugins::packages_of(&["orewyn_test_clients", "orewyn_test_scene"]);
    let dir = only_in(packages, "test:item-on-block");
    common::logs::capture();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = standing(&instance, "Ann", 500).await;
    ann.until(|p| at(&p.client, FLOOR).is_some()).await;
    (instance, ann, dir)
}

async fn give(instance: &Instance, ann: &mut Player, name: &str) {
    scene::stack(instance, "Ann", name);
    ann.until(|p| p.own.at(36) == some(name, 1)).await;
}

const OFF: &str = "lever[face=floor,facing=north,powered=false]";
const ON: &str = "lever[face=floor,facing=north,powered=true]";

#[tokio::test]
async fn the_block_is_used_first_and_a_sneak_passes_it_by() {
    let (instance, mut ann, _dir) = ann().await;
    scene::block(&instance, ON_FLOOR, &format!("minecraft:{OFF}"));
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
        give(&instance, &mut ann, name).await;
        use_on_floor(&mut ann, sequence).await;
        let paid = |p: &Player| match p.own.at(36) {
            Some(tool) => tool.damage == 1,
            None => name == "honeycomb",
        };
        ann.until(paid).await;
        assert_eq!(at(&ann.client, ON_FLOOR), state("air"), "{name}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn two_plugins_of_one_band_take_different_items() {
    let packages = plugins::packages_of(&["orewyn_test_clients", "orewyn_test_scene"]);
    let dir = only_in(packages, "test:take-honeycomb").toggle("test:take-axe", true);
    common::logs::capture();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = standing(&instance, "Ann", 500).await;
    ann.until(|p| at(&p.client, FLOOR).is_some()).await;

    give(&instance, &mut ann, "honeycomb").await;
    use_on_floor(&mut ann, 1).await;
    ann.until(|p| p.own.at(36).is_none()).await;
    assert_eq!(at(&ann.client, ON_FLOOR), state("air"));

    // Neither names cobblestone, so neither takes it: it is placed.
    give(&instance, &mut ann, "cobblestone").await;
    use_on_floor(&mut ann, 2).await;
    ann.until(|p| at(&p.client, ON_FLOOR) == state("cobblestone"))
        .await;

    give(&instance, &mut ann, "iron_axe").await;
    use_on_floor(&mut ann, 3).await;
    ann.until(|p| p.own.at(36).is_some_and(|tool| tool.damage == 1))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn two_plugins_of_one_band_take_one_item_on_different_blocks() {
    let packages = plugins::packages_of(&["orewyn_test_clients", "orewyn_test_scene"]);
    let dir = only_in(packages, "test:strip-log").toggle("test:scrape-copper", true);
    common::logs::capture();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = standing(&instance, "Ann", 500).await;
    ann.until(|p| at(&p.client, FLOOR).is_some()).await;
    give(&instance, &mut ann, "iron_axe").await;

    // Each takes the axe on its own block, at its own cost: 2 on the log, 3 on the copper.
    for (sequence, name, block, damage) in [
        (1, "oak_log", "oak_log[axis=y]", 2),
        (2, "copper_block", "copper_block", 5),
    ] {
        scene::block(&instance, ON_FLOOR, &format!("minecraft:{block}"));
        ann.until(|p| at(&p.client, ON_FLOOR) == state_of(block))
            .await;
        ann.client
            .use_item_on(ON_FLOOR, BlockFace::Up, sequence)
            .await
            .unwrap();
        ann.until(|p| p.own.at(36).is_some_and(|tool| tool.damage == damage))
            .await;
        assert_eq!(at(&ann.client, ON_FLOOR), state_of(block), "{name}");
    }
    instance.shutdown().await;
}
