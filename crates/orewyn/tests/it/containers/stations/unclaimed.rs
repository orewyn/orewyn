//! A loom that no plugin claims takes what a client puts in and makes nothing; the tests of
//! claimed blocks show the work.

use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{ann_with, place_and_open};
use crate::common::building::{start, world};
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
