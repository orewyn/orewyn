//! Plugins and screens: opening, crafting and dragging can be cancelled, and closing is heard.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, providers, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// An instance with `test:hands`, and Ann at `x` with the items. The directory holds the
/// packages: the instance turns the plugin off when it goes, so the caller keeps it.
async fn hands(mode: &str, x: f64, items: &[&str]) -> (Instance, Player, plugins::Dir) {
    common::logs::capture();
    let dir = only("test:hands", "");
    let config = plugins::config(&dir, &world(mode, x, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = Player::new(joined(&instance, "Ann").await);
    for given in items {
        instance.command(&format!("give Ann {given}"));
        ann.wait(300).await;
    }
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
