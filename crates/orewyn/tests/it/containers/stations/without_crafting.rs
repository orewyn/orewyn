//! With `vanilla:crafting` off, looms and cartography tables still work, as they are the core's,
//! while a grindstone and a smithing table make nothing.

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::cartography::{copies, map_in_hotbar, saved_map, scales_and_locks};
use super::{ann_with, loom, place_and_open};
use crate::common::building::{joined, providers, start, world};
use crate::common::clients::only;
use crate::common::inventory::{Player, some};
use crate::common::plugins;

const OFF: &str = "[plugins.\"vanilla:crafting\"]\nenabled = false\n";

fn survival() -> String {
    world("survival", 0.5, None) + OFF
}

#[tokio::test]
async fn a_loom_weaves_without_vanilla_crafting() {
    loom::weaves(&survival()).await;
}

#[tokio::test]
async fn a_cartography_table_copies_without_vanilla_crafting() {
    copies(OFF).await;
}

#[tokio::test]
async fn a_cartography_table_scales_and_locks_without_vanilla_crafting() {
    scales_and_locks(OFF).await;
}

#[tokio::test]
async fn a_cartography_table_with_no_block_copies_without_vanilla_crafting() {
    let save = tempfile::tempdir().unwrap();
    saved_map(save.path(), 0);
    let dir = only("test:station");
    let world = world("creative", 0.5, Some(save.path())) + OFF;
    let config = plugins::config(&dir, &world);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = Player::new(joined(&instance, "Ann").await);
    ann.client.send_packet(&map_in_hotbar(37, 0)).await.unwrap();
    ann.wait(300).await;
    instance.command("give Ann map");
    ann.wait(300).await;
    // The plugin opens a cartography table for hotbar slot 5.
    ann.client.select_slot(5).await.unwrap();
    ann.until(|p| p.open.is_some()).await;
    let window = ann.window();
    // Two inputs, the result and 27 main slots are before the hotbar.
    for from in [30, 31] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    ann.wait(400).await;
    assert_eq!(ann.screen().at(2), some("filled_map", 2));
    instance.shutdown().await;
}

/// Shift-clicks the items after the station from the hotbar slots `from` and gives Ann's
/// screen then.
async fn put_in(items: &[&str], from: &[i16]) -> (Instance, Player) {
    let instance = start(&survival(), "stone").await;
    let mut ann = ann_with(&instance, items).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    for slot in from {
        ann.click(window, *slot, 0, ContainerInput::QuickMove).await;
    }
    ann.wait(400).await;
    (instance, ann)
}

#[tokio::test]
async fn a_grindstone_makes_nothing_without_vanilla_crafting() {
    let items = ["grindstone", "iron_pickaxe", "iron_pickaxe"];
    let (instance, ann) = put_in(&items, &[31, 32]).await;
    assert!(ann.screen().at(0).is_some(), "{:?}", ann.screen());
    assert_eq!(ann.screen().at(2), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_smithing_table_makes_nothing_without_vanilla_crafting() {
    let items = [
        "smithing_table",
        "bolt_armor_trim_smithing_template",
        "iron_boots",
        "diamond",
    ];
    // With no recipe, the table may take none of them into its inputs.
    let (instance, ann) = put_in(&items, &[32, 33, 34]).await;
    assert_eq!(ann.screen().at(3), None);
    instance.shutdown().await;
}
