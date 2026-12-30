//! An `[items]` claim: a plugin makes any item edible and decides what finishing it does
//! (issue #3377).

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use crate::bows::held_uses::shows;
use crate::common;
use common::building::{handled, joined, registry_id, standing, start_plugins, world};
use common::clients::only;
use common::inventory::{Player, some};

async fn hears(ann: &mut Player, line: &str) {
    let mut told = Vec::new();
    for _ in 0..300 {
        told.extend(ann.wait(100).await);
        if told.iter().any(|m| m == line) {
            return;
        }
    }
    panic!("no {line:?}: {told:?}");
}

async fn use_item(ann: &mut Player, sequence: i32) {
    let hand = InteractionHand::MainHand;
    ann.client
        .use_item(hand, (0.0, 0.0), sequence)
        .await
        .unwrap();
}

#[tokio::test]
async fn a_claimed_item_is_used_for_its_time_and_gives_only_what_its_plugin_gives() {
    let dir = only("test:items-claim");
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = standing(&instance, "Ann", 300).await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    handled(&mut bob).await;

    // A stick, which the game cannot eat: others see the use, and letting go stops it.
    instance.command("give Ann stick");
    ann.until(|p| p.own.at(36) == some("stick", 1)).await;
    use_item(&mut ann, 1).await;
    shows(&mut bob, 1, "using").await;
    ann.client.release_use_item(2).await.unwrap();
    shows(&mut bob, 0, "let go").await;
    assert_eq!(ann.own.at(36), some("stick", 1));
    use_item(&mut ann, 3).await;
    hears(&mut ann, "claim minecraft:stick ").await;
    ann.until(|p| p.own.at(36).is_none()).await;

    // A golden apple with a name: the plugin reads it, and the core's own effects stay away.
    instance.command("give Ann golden_apple[custom_name=\"Sour\"]");
    ann.until(|p| p.own.at(36).is_some()).await;
    use_item(&mut ann, 4).await;
    hears(&mut ann, "claim minecraft:golden_apple Sour").await;
    ann.until(|p| p.own.at(36).is_none()).await;
    ann.wait(500).await;
    let absorption = registry_id("attribute", "max_absorption");
    let given = ann.attributes.get(&absorption);
    assert!(given.is_none_or(Vec::is_empty), "{given:?}");
    instance.shutdown().await;
}
