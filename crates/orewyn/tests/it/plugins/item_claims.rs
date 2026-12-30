//! An `[items]` claim: a plugin makes any item edible and decides what finishing it does
//! (issue #3377).

use std::time::Duration;

use orewyn::tools::testclient::Effected;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use crate::bows::held_uses::shows;
use crate::common;
use common::building::{
    HOTBAR, handled, joined, registry_id, start_plugins, until_holds, world,
};
use common::clients::only;

#[tokio::test]
async fn a_claimed_item_is_used_for_its_time_and_gives_only_what_its_plugin_gives() {
    let dir = only("test:items-claim");
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(6.5, 63.0, 0.5).await.unwrap();
    handled(&mut bob).await;
    let speed = registry_id("mob_effect", "speed");
    let started = |got: &[Effected]| {
        let started = got.iter().filter_map(|e| match e {
            Effected::Started {
                effect, amplifier, ..
            } => Some((*effect, *amplifier)),
            _ => None,
        });
        started.collect::<Vec<_>>()
    };
    let hand = InteractionHand::MainHand;

    // A stick, which the game cannot eat: others see the use, and letting go stops it.
    instance.command("give Ann stick");
    until_holds(&mut ann, HOTBAR, "stick").await;
    ann.use_item(hand, (0.0, 0.0), 1).await.unwrap();
    shows(&mut bob, 1, "using").await;
    ann.release_use_item(2).await.unwrap();
    shows(&mut bob, 0, "let go").await;
    ann.use_item(hand, (0.0, 0.0), 3).await.unwrap();
    let got = ann.effected_for(Duration::from_secs(4)).await.unwrap();
    assert_eq!(started(&got), [(speed, 0)], "{got:?}");

    // A golden apple with a name: the plugin reads it, and the core's own effects stay away.
    instance.command("clear Ann");
    instance.command("give Ann golden_apple[custom_name=\"Sour\"]");
    until_holds(&mut ann, HOTBAR, "golden_apple").await;
    ann.use_item(hand, (0.0, 0.0), 4).await.unwrap();
    let got = ann.effected_for(Duration::from_secs(5)).await.unwrap();
    assert_eq!(started(&got), [(speed, 1)], "{got:?}");
    instance.shutdown().await;
}
