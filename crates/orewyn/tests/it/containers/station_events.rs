//! Plugins and screens: opening, crafting and dragging can be cancelled, and closing is heard.

use crate::common;
use crate::common::clock::hurry;

use common::building::{give_ann, item, joined, start_plugins, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// An instance with `test:hands`, and Ann at `x` with the items. The directory holds the
/// packages: the instance turns the plugin off when it goes, so the caller keeps it.
async fn hands(mode: &str, x: f64, items: &[&str]) -> (Instance, Player, plugins::Dir) {
    common::logs::capture();
    let dir = only("test:hands");
    let instance = start_plugins(&dir, &world(mode, x, None)).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    give_ann(&instance, &mut ann, items).await;
    (instance, ann, dir)
}

/// Places a chest on the floor below `at` and uses it with an empty hand.
async fn chest_at(ann: &mut Player, [x, y, z]: [i32; 3]) {
    ann.use_on([x, y - 1, z]).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([x, y, z]).await;
}

#[tokio::test]
async fn a_plugin_keeps_a_chest_shut() {
    hurry();
    // `test:hands` cancels openings west of x = -10.
    let (instance, mut ann, _dir) = hands("creative", -11.5, &["chest"]).await;
    chest_at(&mut ann, [-12, 63, 2]).await;
    ann.wait(600).await;
    assert_eq!(ann.opened, None);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_a_chest_close() {
    let (instance, mut ann, _dir) = hands("creative", 0.5, &["chest"]).await;
    chest_at(&mut ann, [2, 63, 0]).await;
    ann.wait(400).await;
    let window = ann.window();
    ann.client.close_window(window).await.unwrap();
    let messages = ann.wait(600).await;
    assert!(
        messages.iter().any(|m| m == "closed [2, 63, 0]"),
        "{messages:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_refuses_a_craft_and_a_drag() {
    // `test:hands` cancels crafts of buttons and drags over exactly three slots.
    let (instance, mut ann, _dir) = hands("survival", 0.5, &["oak_planks"]).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.wait(400).await;
    assert_eq!(ann.own.at(0), some("oak_button", 1));
    ann.pick(0).await;
    ann.wait(600).await;
    assert_eq!(ann.own.cursor, None);
    assert_eq!(ann.own.at(1), some("oak_planks", 1));

    instance.command("give Ann stone 6");
    ann.wait(300).await;
    // The planks left the hotbar, so the stone is in its first slot.
    ann.pick(36).await;
    ann.click(0, -999, 0, ContainerInput::QuickCraft).await;
    for slot in [9, 10, 11] {
        ann.click(0, slot, 1, ContainerInput::QuickCraft).await;
    }
    ann.click(0, -999, 2, ContainerInput::QuickCraft).await;
    ann.wait(600).await;
    assert_eq!(
        (ann.own.at(9), ann.own.at(10), ann.own.at(11)),
        (None, None, None)
    );
    assert_eq!(ann.own.cursor, some("stone", 6));
    instance.shutdown().await;
}

/// The drop key over a result takes and throws it, and plugins hear the craft and the drop.
/// `test:hands` cancels crafts of buttons.
#[tokio::test]
async fn the_drop_key_crafts_and_throws_a_result() {
    hurry();
    common::logs::capture();
    let dir = only("test:hands").toggle("test:items-see", true);
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    give_ann(&instance, &mut ann, &["oak_log 2"]).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0) == some("oak_planks", 4)).await;
    // With control, as long as the grid makes planks.
    ann.click(0, 0, 1, ContainerInput::Throw).await;
    let messages = ann.wait(1_500).await;
    assert!(
        messages.iter().any(|m| m == "drop minecraft:oak_planks 4"),
        "{messages:?}"
    );
    assert_eq!((ann.own.at(0), ann.own.at(1)), (None, None));
    assert_eq!(ann.own.total(item("oak_planks")), 0);

    // A cancelled craft throws nothing.
    give_ann(&instance, &mut ann, &["oak_planks"]).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0) == some("oak_button", 1)).await;
    ann.click(0, 0, 0, ContainerInput::Throw).await;
    let messages = ann.wait(1_500).await;
    assert!(
        !messages.iter().any(|m| m.starts_with("drop ")),
        "{messages:?}"
    );
    assert_eq!(ann.own.at(1), some("oak_planks", 1));
    instance.shutdown().await;
}

/// An instance with `test:station`, which opens a station when a hotbar slot is selected.
async fn stations(item: &str) -> (Instance, Player, plugins::Dir) {
    common::logs::capture();
    let dir = only("test:station");
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command(&format!("give Ann {item}"));
    ann.wait(300).await;
    (instance, ann, dir)
}

async fn open_station(ann: &mut Player, slot: u8) {
    ann.client.select_slot(slot.into()).await.unwrap();
    ann.until(|p| p.open.is_some()).await;
}

#[tokio::test]
async fn a_crafting_table_with_no_block_crafts_and_gives_back() {
    let (instance, mut ann, _dir) = stations("oak_log 2").await;
    open_station(&mut ann, 1).await;
    let window = ann.window();
    // The result, the 9 grid slots, 27 main slots, then the hotbar with the logs.
    ann.click(window, 37, 0, ContainerInput::QuickMove).await;
    ann.wait(600).await;
    assert_eq!(ann.screen().at(1), some("oak_log", 2));
    assert_eq!(ann.screen().at(0), some("oak_planks", 4));
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    ann.wait(600).await;
    assert_eq!(ann.screen().cursor, some("oak_planks", 4));
    assert_eq!(ann.screen().at(1), some("oak_log", 1));
    // What lies in the grid and on the cursor comes back.
    ann.close().await;
    let held = |name, count| ann.own.slots.iter().any(|s| Some(s.1) == some(name, count));
    assert!(held("oak_log", 1) && held("oak_planks", 4), "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ender_chest_with_no_block_keeps_its_items() {
    let (instance, mut ann, _dir) = stations("stone 5").await;
    open_station(&mut ann, 2).await;
    let window = ann.window();
    // 27 slots of the chest, 27 main slots, then the hotbar with the stone.
    ann.click(window, 54, 0, ContainerInput::QuickMove).await;
    ann.wait(600).await;
    assert_eq!(ann.screen().at(0), some("stone", 5));
    ann.close().await;
    ann.client.select_slot(0).await.unwrap();
    open_station(&mut ann, 2).await;
    ann.until(|p| p.screen().at(0) == some("stone", 5)).await;
    instance.shutdown().await;
}
