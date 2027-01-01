//! What a furnace pays in experience, when emptied or broken, and that it is kept.

use crate::common;
use crate::common::clock::hurry;
use crate::common::recipes;
use crate::common::scene;
use crate::common::scene::start;

use super::place_and_open;
use common::building::{joined, world};
use common::inventory::{Player, some};
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

/// Ann with a furnace in front of them that has cooked one scrap, and its open window.
async fn smelted(instance: &Instance) -> (Player, i32) {
    let mut ann = Player::new(joined(instance, "Ann").await);
    scene::give(instance, "Ann", "furnace", 1);
    // Worth 2 points, so nothing is left to chance.
    scene::give(instance, "Ann", "ancient_debris", 1);
    scene::give(instance, "Ann", "coal", 1);
    ann.until(|p| p.own.at(36) == some("furnace", 1) && p.own.at(38) == some("coal", 1))
        .await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    ann.until_shows(&[(2, some("netherite_scrap", 1))]).await;
    (ann, window)
}

#[tokio::test]
async fn taking_from_a_furnace_pays_the_experience_once_and_it_is_kept() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    recipes::pack(&dir.path().join("world"));
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let (mut ann, window) = smelted(&instance).await;
    assert_eq!(ann.experience, None);
    ann.click(window, 2, 0, ContainerInput::QuickMove).await;
    // The points come as orbs, which fly to the player and are taken one by one.
    ann.until(|p| !p.collected.is_empty() && p.experience == Some((0, 2)))
        .await;
    ann.stays(2_000, |p| p.experience == Some((0, 2))).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    // The bar comes with the chunks, which `joined` reads past.
    let mut ann = Player::new(join(&instance, "Ann").await.0);
    ann.until(|p| p.experience == Some((0, 2))).await;
    ann.stays(2_000, |p| p.experience == Some((0, 2))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_broken_furnace_drops_the_experience_that_it_owes() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    recipes::pack(&dir.path().join("world"));
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let (mut ann, _) = smelted(&instance).await;
    instance.command("setblock 2 63 0 air destroy");
    ann.until(|p| p.experience == Some((0, 2))).await;
    ann.stays(3_000, |p| p.experience == Some((0, 2))).await;
    drop(ann);
    instance.shutdown().await;
}
