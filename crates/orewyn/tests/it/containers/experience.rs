//! What a furnace pays in experience, when emptied or broken, and that it is kept.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use common::building::{joined, start, world};
use common::inventory::{Player, some};
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// The top of the floor block under the furnace.
const FLOOR: [i32; 3] = [2, 62, 0];
const PLACED: [i32; 3] = [2, 63, 0];

/// Ann with a furnace in front of them that has cooked one scrap, and its open window.
async fn smelted(instance: &Instance) -> (Player, i32) {
    let mut ann = Player::new(joined(instance, "Ann").await);
    instance.command("give Ann furnace");
    // Worth 2 points, so nothing is left to chance.
    instance.command("give Ann ancient_debris");
    instance.command("give Ann coal");
    ann.wait(300).await;
    ann.use_on(FLOOR).await;
    ann.client.select_slot(8).await.unwrap();
    ann.use_on(PLACED).await;
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.wait(11_000).await;
    assert_eq!(ann.screen().at(2), some("netherite_scrap", 1));
    (ann, window)
}

#[tokio::test]
async fn taking_from_a_furnace_pays_the_experience_once_and_it_is_kept() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let (mut ann, window) = smelted(&instance).await;
    assert_eq!(ann.experience, None);
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    // The points come as orbs, which fly to the player and are taken one by one.
    ann.wait(2_000).await;
    assert!(!ann.collected.is_empty());
    assert_eq!(ann.experience, Some((0, 2)));
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    // The bar comes with the chunks, which `joined` reads past.
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    ann.wait(2_000).await;
    assert_eq!(ann.experience, Some((0, 2)));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_broken_furnace_drops_the_experience_that_it_owes() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let (mut ann, _) = smelted(&instance).await;
    instance.command("setblock 2 63 0 air destroy");
    ann.wait(3_000).await;
    assert_eq!(ann.experience, Some((0, 2)));
    drop(ann);
    instance.shutdown().await;
}
