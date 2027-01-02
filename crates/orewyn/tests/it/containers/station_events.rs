//! Plugins and screens: opening, crafting and dragging can be cancelled, and closing is heard.

use super::give_ann;
use crate::common;
use crate::common::clock::hurry;
use crate::common::recipes;
use crate::common::scene;

use common::building::{item, joined, start_plugins, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::nothing_for;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// An instance with `test:hands`, and Ann at `x` with the items. The directory holds the
/// packages: the instance turns the plugin off when it goes, so the caller keeps it.
async fn hands(mode: &str, x: f64, items: &[&str]) -> (Instance, Player, plugins::Dir) {
    common::logs::capture();
    let dir = scene::add(only("test:hands"));
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let instance = start_plugins(&dir, &world(mode, x, Some(&folder))).await;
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
    // `test:hands` cancels openings west of x = -10.
    let (instance, mut ann, _dir) = hands("creative", -11.5, &["chest"]).await;
    chest_at(&mut ann, [-12, 63, 2]).await;
    // The use was acknowledged, and no screen follows.
    ann.stays(600, |p| p.opened.is_none()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_hears_a_chest_close() {
    let (instance, mut ann, _dir) = hands("creative", 0.5, &["chest"]).await;
    chest_at(&mut ann, [2, 63, 0]).await;
    ann.until(|p| p.open.is_some()).await;
    let window = ann.window();
    ann.client.close_window(window).await.unwrap();
    ann.until_said(|_, said| said.iter().any(|m| m == "closed [2, 63, 0]"))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_refuses_a_craft_and_a_drag() {
    // `test:hands` cancels crafts of buttons and drags over exactly three slots.
    let (instance, mut ann, _dir) = hands("survival", 0.5, &["oak_planks"]).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0) == some("oak_button", 1)).await;
    ann.click_shown(0, 0, 0, ContainerInput::Pickup).await;
    assert_eq!(ann.own.cursor, None);
    assert_eq!(ann.own.at(1), some("oak_planks", 1));

    scene::give(&instance, "Ann", "stone", 6);
    // The planks left the hotbar, so the stone is in its first slot.
    ann.until(|p| p.own.at(36) == some("stone", 6)).await;
    ann.pick(36).await;
    ann.until(|p| p.own.cursor == some("stone", 6)).await;
    ann.click_shown(0, -999, 0, ContainerInput::QuickCraft)
        .await;
    for slot in [9, 10, 11] {
        ann.click_shown(0, slot, 1, ContainerInput::QuickCraft)
            .await;
    }
    ann.click_shown(0, -999, 2, ContainerInput::QuickCraft)
        .await;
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
    let dir = scene::add(only("test:hands").toggle("test:items-see", true));
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let instance = start_plugins(&dir, &world("survival", 0.5, Some(&folder))).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    give_ann(&instance, &mut ann, &["oak_log 2"]).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0) == some("oak_planks", 4)).await;
    // With control, as long as the grid makes planks.
    ann.click(0, 0, 1, ContainerInput::Throw).await;
    ann.until_said(|p, said| {
        let dropped = said.iter().any(|m| m == "drop minecraft:oak_planks 4");
        dropped && p.own.at(0).is_none() && p.own.at(1).is_none()
    })
    .await;
    assert_eq!((ann.own.at(0), ann.own.at(1)), (None, None));
    assert_eq!(ann.own.total(item("oak_planks")), 0);

    // A cancelled craft throws nothing.
    give_ann(&instance, &mut ann, &["oak_planks"]).await;
    ann.pick(36).await;
    ann.pick(1).await;
    ann.until(|p| p.own.at(0) == some("oak_button", 1)).await;
    let messages = ann.click_shown(0, 0, 0, ContainerInput::Throw).await;
    assert!(
        !messages.iter().any(|m| m.starts_with("drop ")),
        "{messages:?}"
    );
    nothing_for(
        &mut ann.client,
        1_500,
        |s| matches!(s, Seen::Message(m) if m.starts_with("drop ")),
    )
    .await;
    assert_eq!(ann.own.at(1), some("oak_planks", 1));
    instance.shutdown().await;
}

/// An instance with `test:station`, which opens a station when a hotbar slot is selected.
async fn stations(item: &str) -> (Instance, Player, plugins::Dir) {
    common::logs::capture();
    let dir = scene::add(only("test:station"));
    let folder = dir.path.join("world");
    recipes::pack(&folder);
    let instance = start_plugins(&dir, &world("survival", 0.5, Some(&folder))).await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    scene::stack(&instance, "Ann", item);
    ann.until(|p| p.own.at(36).is_some()).await;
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
    ann.until_shows(&[(1, some("oak_log", 2)), (0, some("oak_planks", 4))])
        .await;
    ann.click(window, 0, 0, ContainerInput::Pickup).await;
    ann.until(|p| p.screen().cursor == some("oak_planks", 4))
        .await;
    ann.until_shows(&[(1, some("oak_log", 1))]).await;
    // What lies in the grid and on the cursor comes back.
    ann.close().await;
    ann.until(|p| {
        let held = |name, count| p.own.slots.iter().any(|s| Some(s.1) == some(name, count));
        held("oak_log", 1) && held("oak_planks", 4)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_ender_chest_with_no_block_keeps_its_items() {
    let (instance, mut ann, _dir) = stations("stone 5").await;
    open_station(&mut ann, 2).await;
    let window = ann.window();
    // 27 slots of the chest, 27 main slots, then the hotbar with the stone.
    ann.click(window, 54, 0, ContainerInput::QuickMove).await;
    ann.until_shows(&[(0, some("stone", 5))]).await;
    ann.close().await;
    ann.client.select_slot(0).await.unwrap();
    open_station(&mut ann, 2).await;
    ann.until(|p| p.screen().at(0) == some("stone", 5)).await;
    instance.shutdown().await;
}
