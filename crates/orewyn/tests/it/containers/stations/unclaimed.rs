//! A station that no plugin claims takes what a client puts in and makes nothing; the tests of
//! claimed blocks show the work.

use crate::common::scene::start;
use orewyn::tools::testclient::protocol::generated::play::serverbound::RenameItem;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{ann_with, place_and_open};
use crate::common::building::world;
use crate::common::inventory::some;

#[tokio::test]
async fn an_unclaimed_loom_makes_nothing() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let items = ["loom", "white_banner", "red_dye"];
    let mut ann = ann_with(&instance, &items).await;
    place_and_open(&mut ann).await;
    ann.until(|p| p.open.is_some()).await;
    let window = ann.window();
    // Banner, dye, pattern item, result and 27 main slots are before the hotbar.
    for from in [32, 33] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    ann.until_shows(&[(0, some("white_banner", 1)), (1, some("red_dye", 1))])
        .await;
    ann.client.click_button(window, 0).await.unwrap();
    // A click on the empty result: what it shows comes after what the button did.
    ann.click_shown(window, 3, 0, ContainerInput::Pickup).await;
    assert_eq!(ann.screen().at(0), some("white_banner", 1));
    assert_eq!(ann.screen().at(3), None);
    instance.shutdown().await;
}

#[tokio::test]
async fn an_unclaimed_grindstone_takes_only_what_wears_or_is_enchanted() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["grindstone", "stone 4", "iron_pickaxe"]).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    ann.until(|p| p.open.is_some()).await;
    ann.click_shown(window, 31, 0, ContainerInput::Pickup).await;
    ann.click_shown(window, 0, 0, ContainerInput::Pickup).await;
    assert_eq!(ann.screen().at(0), None);
    ann.click(window, 31, 0, ContainerInput::Pickup).await;
    ann.click(window, 32, 0, ContainerInput::QuickMove).await;
    // One tool without enchantments has nothing to lose.
    ann.until_shows(&[(0, some("iron_pickaxe", 1)), (2, None)])
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_unclaimed_anvil_makes_nothing() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = ann_with(&instance, &["anvil", "diamond_sword"]).await;
    place_and_open(&mut ann).await;
    ann.until(|p| p.open.is_some()).await;
    let window = ann.window();
    // Two inputs, the result and 27 main slots are before the hotbar.
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    let name = RenameItem {
        name: "Edge".to_owned().try_into().unwrap(),
    };
    ann.client.send_packet(&name).await.unwrap();
    ann.click_shown(window, 2, 0, ContainerInput::Pickup).await;
    ann.stays(600, |p| {
        p.screen().cursor.is_none() && p.shows(&[(0, some("diamond_sword", 1)), (2, None)])
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn an_unclaimed_enchanting_table_offers_nothing() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let items = ["enchanting_table", "diamond_sword", "lapis_lazuli 5"];
    let mut ann = ann_with(&instance, &items).await;
    place_and_open(&mut ann).await;
    ann.until(|p| p.open.is_some()).await;
    let window = ann.window();
    // The item, the lapis lazuli and 27 main slots are before the hotbar.
    ann.click(window, 30, 0, ContainerInput::QuickMove).await;
    ann.click(window, 31, 0, ContainerInput::QuickMove).await;
    ann.until_shows(&[(0, some("diamond_sword", 1)), (1, some("lapis_lazuli", 5))])
        .await;
    ann.stays(600, |p| {
        (0..3).all(|i| p.data.get(&i).copied().unwrap_or(0) == 0)
    })
    .await;
    instance.shutdown().await;
}
