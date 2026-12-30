//! A player throws a bottle o' enchanting, and it breaks into experience (issue #975).

use crate::common::answers::seen_until;
use orewyn::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen};

use crate::common;
use common::building::{HOTBAR, joined, start, world};
use common::mobs::spawned;
use common::setups::fill_in_survival;
use common::worlds::{nothing_for, others_until};

/// Looks down, so that the bottle breaks at the thrower's feet.
const DOWN: (f32, f32) = (0.0, 90.0);

/// The level events of the bottle that breaks.
fn events(got: &[Seen]) -> Vec<i32> {
    got.iter()
        .filter_map(|s| match s {
            Seen::LevelEvent(event @ (2002 | 1053), ..) => Some(*event),
            _ => None,
        })
        .collect()
}

/// The points of the last experience bar.
fn total(got: &[Seen]) -> Option<i32> {
    got.iter().rev().find_map(|s| match s {
        Seen::Experience { total, .. } => Some(*total),
        _ => None,
    })
}

#[tokio::test]
async fn a_thrown_bottle_splashes_and_gives_its_thrower_experience() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    fill_in_survival(&instance, &mut ann, HOTBAR, "experience_bottle", Vec::new()).await;

    ann.use_item(InteractionHand::MainHand, DOWN, 1)
        .await
        .unwrap();
    // A bottle holds 3 to 11 points, in orbs that are picked up one after the other.
    let enough = |t: i32| (3..=11).contains(&t);
    let got = seen_until(&mut ann, |got| {
        events(got).len() >= 2 && total(got).is_some_and(enough)
    })
    .await;
    assert_eq!(events(&got), [2002, 1053], "{got:?}");
    assert!(total(&got).is_some_and(enough), "{got:?}");

    let came =
        |of: &[Other]| spawned(of, "experience_bottle") > 0 && spawned(of, "experience_orb") > 0;
    let others = others_until(&mut bob, came).await;
    assert!(came(&others), "{others:?}");

    nothing_for(&mut ann, 2_000, |s| match s {
        Seen::LevelEvent(event, ..) => matches!(event, 2002 | 1053),
        Seen::Experience { total, .. } => !enough(*total),
        _ => false,
    })
    .await;
    instance.shutdown().await;
}
