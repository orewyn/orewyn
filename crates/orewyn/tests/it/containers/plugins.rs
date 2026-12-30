//! Plugins and containers: a plugin cancels a click in a chest, and a menu never moves an item
//! of the player (milestone 0.2.2).

use std::time::Instant;

use crate::common;

use super::survivor;
use common::building::{start_plugins, world};
use common::clients::only;
use common::inventory::{Player, some};
use common::movement::PATIENCE;
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

#[tokio::test]
async fn a_plugin_cancels_a_click_in_a_chest() {
    common::logs::capture();
    // `test:hands` cancels clicks in containers west of x = 0.
    let dir = only("test:hands");
    let instance = start_plugins(&dir, &world("creative", 0.5, None)).await;
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann chest");
    instance.command("give Ann stone 3");
    ann.until(|p| p.own.at(36) == some("chest", 1) && p.own.at(37) == some("stone", 3))
        .await;
    ann.use_on([-2, 62, 0]).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on([-2, 63, 0]).await;
    let window = ann.window();
    ann.click(window, 55, 0, ContainerInput::QuickMove).await;
    // A click in the player's own inventory passes, and the plugin reacts: its message
    // comes after all that the click in the chest led to.
    ann.client.close_window(window).await.unwrap();
    ann.pick(37).await;
    let passed = "click 37 ClickMode::Pickup None";
    let messages = said_until(&mut ann, passed).await;
    // The plugin heard nothing react, the chest is empty and the client has its stone back.
    let first = messages.iter().find(|m| m.starts_with("click"));
    assert_eq!(first.map(String::as_str), Some(passed), "{messages:?}");
    assert_eq!(ann.screen().at(0), None);
    assert_eq!(ann.screen().at(55), some("stone", 3));
    ann.until(|p| p.own.cursor == some("stone", 3)).await;
    instance.shutdown().await;
}

/// The chat messages up to and with `last`; the player keeps what else arrives.
async fn said_until(ann: &mut Player, last: &str) -> Vec<String> {
    let deadline = Instant::now() + PATIENCE;
    let mut said = Vec::new();
    while !said.iter().any(|m| m == last) {
        assert!(Instant::now() < deadline, "{said:?}");
        said.extend(ann.wait(100).await);
    }
    said
}

#[tokio::test]
async fn no_click_on_a_menu_moves_an_item_of_the_player() {
    let dir = only("test:menu");
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    // The worlds here have no chunks to wait for.
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    // The plugin closes its menu 10 ticks after the join, and the clicks name a closed one.
    common::clock::ticks_pass(&instance, 11).await;
    instance.command("give Ann stone 5");
    ann.until(|p| p.own.at(36) == some("stone", 5)).await;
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
    // The answer to a click in the own window comes after those were handled.
    ann.click_shown(0, 9, 0, ContainerInput::Pickup).await;
    ann.stays(600, |p| {
        let own = &p.own;
        own.at(36) == some("stone", 5) && (own.slots.len(), own.cursor) == (1, None)
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_placement_gives_the_client_its_item_back() {
    // `test:hands` cancels uses of blocks past x = 50.
    let dir = only("test:hands");
    let instance = start_plugins(&dir, &world("survival", 50.5, None)).await;
    let mut ann = survivor(&instance, "Ann").await;
    instance.command("give Ann stone 3");
    ann.until(|p| p.own.at(36) == some("stone", 3)).await;
    // Forget what the instance said, so that only a new packet fills the slot again.
    ann.own.slots.clear();
    ann.use_on([52, 62, 1]).await;
    ann.until(|p| p.own.at(36) == some("stone", 3)).await;
    instance.shutdown().await;
}
