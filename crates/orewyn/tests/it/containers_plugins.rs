//! Plugins and containers: a plugin cancels a click in a chest, and a menu never moves an item
//! of the player (milestone 0.2.2).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, providers, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

async fn survivor(instance: &Instance, name: &str) -> Player {
    Player::new(joined(instance, name).await)
}

#[tokio::test]
async fn a_plugin_cancels_a_click_in_a_chest() {
    common::logs::capture();
    // `test:hands` cancels clicks in containers west of x = 0.
    let dir = only("test:hands", "");
    let config = plugins::config(&dir, &world("creative", 0.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann chest");
    instance.command("give Ann stone 3");
    ann.wait(300).await;
    ann.use_on([-2, 62, 0]).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([-2, 63, 0]).await;
    let window = ann.window();
    ann.click(window, 55, 0, ContainerInput::QuickMove).await;
    let messages = ann.wait(600).await;
    // The plugin heard nothing react, the chest is empty and the client has its stone back.
    assert!(
        !messages.iter().any(|m| m.starts_with("click")),
        "{messages:?}"
    );
    assert_eq!(ann.screen().at(0), None);
    assert_eq!(ann.screen().at(55), some("stone", 3));
    ann.close().await;
    // A click in the player's own inventory passes, and the plugin reacts.
    ann.pick(37).await;
    let messages = ann.wait(600).await;
    assert!(
        messages
            .iter()
            .any(|m| m == "click 37 ClickMode::Pickup None"),
        "{messages:?}"
    );
    assert_eq!(ann.own.cursor, some("stone", 3));
    instance.shutdown().await;
}

#[tokio::test]
async fn no_click_on_a_menu_moves_an_item_of_the_player() {
    let dir = only("test:menu", "");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    // The worlds here have no chunks to wait for.
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    ann.wait(500).await;
    instance.command("give Ann stone 5");
    ann.wait(300).await;
    // The player's hotbar is below two rows of 9 and the 27 main slots.
    let hotbar = 45;
    for (slot, button, input) in [
        (hotbar, 0, ContainerInput::Swap),
        (hotbar, 40, ContainerInput::Swap),
        (hotbar, 0, ContainerInput::Throw),
        (hotbar, 0, ContainerInput::PickupAll),
        (-999, 0, ContainerInput::QuickCraft),
        (hotbar, 1, ContainerInput::QuickCraft),
        (hotbar, 0, ContainerInput::QuickMove),
        (hotbar, 0, ContainerInput::Pickup),
    ] {
        ann.click(1, slot, button, input).await;
    }
    ann.wait(600).await;
    assert_eq!(ann.own.at(36), some("stone", 5));
    assert_eq!((ann.own.slots.len(), ann.own.cursor), (1, None));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_placement_gives_the_client_its_item_back() {
    // `test:hands` cancels uses of blocks past x = 50.
    let dir = only("test:hands", "");
    let config = plugins::config(&dir, &world("survival", 50.5, None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .expect("instance starts");
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann stone 3");
    ann.wait(300).await;
    // Forget what the instance said, so that only a new packet fills the slot again.
    ann.own.slots.clear();
    ann.use_on([52, 62, 1]).await;
    assert_eq!(ann.own.at(36), some("stone", 3));
    instance.shutdown().await;
}
