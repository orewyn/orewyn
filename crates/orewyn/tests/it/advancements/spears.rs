//! One charge of a spear that meets many mobs earns an advancement (issue #3735).

use std::time::Duration;

use orewyn::tools::testclient::Other;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;

use super::{earned, saved};
use crate::common::building::{joined, mob_world};
use crate::common::clock::InGame;
use crate::common::fights::fought_for_ticks;
use crate::common::folders::vanilla_advancements;
use crate::common::scene;
use crate::common::worlds::others_until;

/// Ann walks with a raised spear through `cows` cows that stand in one place. What the
/// instance saved of her advancements. The charge is seen to hurt a cow.
async fn charged(cows: usize) -> serde_json::Value {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let config = format!(
        "{}storage = \"vanilla:anvil\"\npath = {:?}\n",
        mob_world("survival"),
        folder.display()
    );
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::stack(&instance, "Ann", "diamond_spear");
    for _ in 0..cows {
        scene::summon(&instance, "cow", [9.5, 63.0, 0.5], "{NoAI:1b}");
    }
    // Down, as a cow is lower than her eyes.
    let look = (-90.0, 12.0);
    ann.look(look.0, look.1).await.unwrap();
    fought_for_ticks(&instance, &mut ann, 70).await;
    let hand = InteractionHand::MainHand;
    ann.use_item(hand, look, 1).await.unwrap();
    fought_for_ticks(&instance, &mut ann, 15).await;
    let mut got = Vec::new();
    for step in 1..=15 {
        let x = 0.5 + f64::from(step) * 0.4;
        ann.move_to(x, 63.0, 0.5).await.unwrap();
        got.extend(ann.others_in(Duration::from_millis(50)).await.unwrap());
    }
    let hurt = |got: &[Other]| got.iter().any(|o| matches!(o, Other::Damaged(_)));
    if !hurt(&got) {
        got = others_until(&mut ann, hurt).await;
    }
    assert!(hurt(&got), "{got:?}");
    drop(ann);
    instance.shutdown().await;
    saved(&folder)
}

#[tokio::test]
async fn a_charge_that_meets_five_mobs_earns_its_advancement_and_four_do_not() {
    let five = charged(5).await;
    earned(&five, "adventure/spear_many_mobs", "spear_many_mobs");
    let four = charged(4).await;
    let many = &four["minecraft:adventure/spear_many_mobs"]["criteria"];
    assert!(many["spear_many_mobs"].is_null(), "{four:#}");
}
