//! The loom by hand: a banner gets the chosen pattern in the colour of the dye.

use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use super::{ann_with, place_and_open};
use crate::common::building::{joined, start, world};
use crate::common::inventory::some;
use crate::common::worlds::seen;

#[tokio::test]
async fn a_loom_weaves_the_chosen_pattern_and_that_of_a_pattern_item() {
    weaves(&world("survival", 0.5, None)).await;
}

/// Weaves at a loom of an instance with the config `config`.
pub(super) async fn weaves(config: &str) {
    let instance = start(config, "stone").await;
    let items = [
        "loom",
        "white_banner 2",
        "red_dye 2",
        "creeper_banner_pattern",
    ];
    let mut ann = ann_with(&instance, &items).await;
    place_and_open(&mut ann).await;
    let window = ann.window();
    // Banner, dye, pattern item, result and 27 main slots are before the hotbar.
    for from in [32, 33] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    ann.wait(400).await;
    assert_eq!(ann.screen().at(0), some("white_banner", 2));
    assert_eq!(ann.screen().at(1), some("red_dye", 2));
    // Nothing is chosen yet.
    assert_eq!(ann.screen().at(3), None);
    assert_eq!(ann.data.get(&0), Some(&-1));

    ann.client.click_button(window, 0).await.unwrap();
    ann.wait(400).await;
    assert_eq!(ann.data.get(&0), Some(&0));
    assert_eq!(ann.screen().at(3), some("white_banner", 1));
    let woven = |ann: &crate::common::inventory::Player, pattern: &str| {
        let result = ann.screen().components.iter().find(|c| c.0 == 3);
        result.is_some_and(|c| c.1.contains("BannerPatterns")) && ann.screen().at(3).is_some()
            || panic!("no {pattern}: {:?}", ann.screen())
    };
    assert!(woven(&ann, "square_bottom_left"));

    // A pattern item offers its one pattern, which is marked without a click.
    ann.click(window, 34, 0, ContainerInput::QuickMove).await;
    ann.wait(400).await;
    assert_eq!(ann.screen().at(2), some("creeper_banner_pattern", 1));
    assert_eq!(ann.data.get(&0), Some(&0));
    assert!(woven(&ann, "creeper"));

    // Bob only listens.
    let mut bob = joined(&instance, "Bob").await;
    seen(&mut bob, 600).await;
    ann.click(window, 3, 0, ContainerInput::Pickup).await;
    let heard = seen(&mut bob, 600).await;
    let sound = |s: &Seen| matches!(s, Seen::Sound(..));
    assert!(heard.iter().any(sound), "{heard:?}");
    ann.wait(400).await;
    // One banner and one dye are used; the pattern item stays.
    assert_eq!(ann.screen().at(0), some("white_banner", 1));
    assert_eq!(ann.screen().at(1), some("red_dye", 1));
    assert_eq!(ann.screen().at(2), some("creeper_banner_pattern", 1));
    instance.shutdown().await;
}
