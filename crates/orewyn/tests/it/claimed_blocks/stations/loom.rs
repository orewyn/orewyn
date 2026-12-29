//! A claimed loom: the client chooses a pattern, and `test:stations` says what is woven.

use orewyn::tools::testclient::protocol::generated::types::ContainerInput;
use orewyn::tools::testclient::{Seen, TestClient};

use super::{open, start_plugins, stations};
use crate::common::building::{joined, world};
use crate::common::inventory::{Player, some};
use crate::common::worlds::{seen, until};

#[tokio::test]
async fn a_claimed_loom_weaves_the_chosen_pattern_and_that_of_a_pattern_item() {
    let dir = stations();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let items = ["white_banner 2", "red_dye 2", "creeper_banner_pattern"];
    let mut ann = Player::new(joined(&instance, "Ann").await);
    open(&instance, &mut ann, "loom", &items).await;
    ann.wait(300).await;
    let window = ann.window();
    // Banner, dye, pattern item, result and 27 main slots are before the hotbar.
    for from in [32, 33] {
        ann.click(window, from, 0, ContainerInput::QuickMove).await;
    }
    // Nothing is chosen yet.
    let put = [
        (0, some("white_banner", 2)),
        (1, some("red_dye", 2)),
        (3, None),
    ];
    let unchosen = |p: &Player| p.shows(&put) && p.data.get(&0) == Some(&-1);
    ann.until(unchosen).await;
    ann.stays(400, unchosen).await;

    ann.client.click_button(window, 0).await.unwrap();
    // The plugin names the banner after the pattern that it was asked about.
    let woven = |ann: &Player, pattern: &str| {
        let result = ann.screen().components.iter().find(|c| c.0 == 3);
        ann.data.get(&0) == Some(&0)
            && ann.shows(&[(3, some("white_banner", 1))])
            && result.is_some_and(|c| c.1.contains(pattern))
    };
    ann.until(|p| woven(p, "square_bottom_left")).await;

    // A pattern item offers its one pattern, which is marked without a click.
    ann.click(window, 34, 0, ContainerInput::QuickMove).await;
    let pattern = (2, some("creeper_banner_pattern", 1));
    ann.until(|p| p.shows(&[pattern]) && woven(p, "creeper"))
        .await;

    // Bob only listens.
    let mut bob = joined(&instance, "Bob").await;
    seen(&mut bob, 600).await;
    ann.click(window, 3, 0, ContainerInput::Pickup).await;
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let sound = |heard: &[Seen]| heard.iter().any(|s| matches!(s, Seen::Sound(..)));
    let heard = until(&mut bob, read, sound).await;
    assert!(sound(&heard), "{heard:?}");
    // One banner and one dye are used; the pattern item stays.
    let left = [
        (0, some("white_banner", 1)),
        (1, some("red_dye", 1)),
        pattern,
    ];
    ann.until_shows(&left).await;
    instance.shutdown().await;
}
