//! A player throws a bottle o' enchanting, and it breaks into experience (issue #975).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen};

use crate::common;
use common::building::{HOTBAR, item, joined, start, world};
use common::worlds::{entity_kind, seen};

/// Looks down, so that the bottle breaks at the thrower's feet.
const DOWN: (f32, f32) = (0.0, 90.0);

#[tokio::test]
async fn a_thrown_bottle_splashes_and_gives_its_thrower_experience() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    instance.command("gamemode creative Ann");
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    ann.set_creative_stack(HOTBAR, item("experience_bottle"), 1, Vec::new())
        .await
        .unwrap();
    // Before the mode changes back, the slot has to be filled.
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    instance.command("gamemode survival Ann");
    seen(&mut ann, 300).await;
    bob.others_for(Duration::from_millis(100)).await.unwrap();

    ann.use_item(InteractionHand::MainHand, DOWN, 1)
        .await
        .unwrap();
    let got = seen(&mut ann, 2_500).await;

    let others = bob.others_for(Duration::from_millis(200)).await.unwrap();
    let bottle = entity_kind("experience_bottle");
    let orb = entity_kind("experience_orb");
    let spawned = |wanted| {
        others
            .iter()
            .any(|o| matches!(o, Other::Spawned { kind, .. } if *kind == wanted))
    };
    assert!(spawned(bottle) && spawned(orb), "{others:?}");

    let events: Vec<i32> = got
        .iter()
        .filter_map(|s| match s {
            Seen::LevelEvent(event @ (2002 | 1053), ..) => Some(*event),
            _ => None,
        })
        .collect();
    assert_eq!(events, [2002, 1053], "{got:?}");
    let total = got.iter().rev().find_map(|s| match s {
        Seen::Experience { total, .. } => Some(*total),
        _ => None,
    });
    assert!(
        total.is_some_and(|t| (3..=11).contains(&t)),
        "{total:?} {got:?}"
    );
    instance.shutdown().await;
}
