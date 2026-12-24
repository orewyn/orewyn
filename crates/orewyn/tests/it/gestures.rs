//! A client sees what another player holds and wears, its arm swings and the cracks in the block
//! that it mines (ADR i0188).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::building::{HOTBAR, dig, item, joined, place, start, world};
use common::worlds::join;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Other, TestClient};

const MAIN_HAND: u8 = 0;
const OFF_HAND: u8 = 1;
const HEAD: u8 = 5;
/// The head and off hand slots of the inventory window.
const HELMET: i16 = 5;
const OFF: i16 = 45;

async fn seen(client: &mut TestClient, ms: u64) -> Vec<Other> {
    client.others_for(Duration::from_millis(ms)).await.unwrap()
}

/// Everything that `of` says about an equipment slot, in order.
fn worn(of: &[Other], slot: u8) -> Vec<Option<i32>> {
    of.iter()
        .filter_map(|o| match o {
            Other::Equipped { slots, .. } => slots.iter().find(|(s, _)| *s == slot),
            _ => None,
        })
        .map(|(_, item)| *item)
        .collect()
}

fn stages(of: &[Other]) -> Vec<u8> {
    of.iter()
        .filter_map(|o| match o {
            Other::Cracked { stage, .. } => Some(*stage),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn others_see_what_a_player_holds_and_wears() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.set_creative_slot(HOTBAR, item("stone")).await.unwrap();
    ann.set_creative_slot(HELMET, item("iron_helmet"))
        .await
        .unwrap();
    seen(&mut ann, 300).await;

    // Who comes later sees what is already there. Waiting for chunks would drop the news.
    let (mut bob, _) = join(&instance, "Bob").await;
    let got = seen(&mut bob, 1_500).await;
    assert_eq!(worn(&got, MAIN_HAND), [Some(item("stone"))], "{got:?}");
    assert_eq!(worn(&got, HEAD), [Some(item("iron_helmet"))], "{got:?}");
    assert_eq!(worn(&got, OFF_HAND), [], "{got:?}");

    ann.select_slot(1).await.unwrap();
    let got = seen(&mut bob, 500).await;
    assert_eq!(worn(&got, MAIN_HAND), [None], "{got:?}");
    assert_eq!(worn(&got, HEAD), [], "only what changed: {got:?}");

    ann.set_creative_slot(OFF, item("torch")).await.unwrap();
    let got = seen(&mut bob, 500).await;
    assert_eq!(worn(&got, OFF_HAND), [Some(item("torch"))], "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_a_swing_and_the_arm_that_placed_a_block() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    seen(&mut bob, 500).await;
    let swung = |of: &[Other]| {
        of.iter().any(|o| {
            matches!(
                o,
                Other::Swung {
                    off_hand: false,
                    ..
                }
            )
        })
    };

    ann.swing().await.unwrap();
    let got = seen(&mut bob, 500).await;
    assert!(swung(&got), "{got:?}");

    // The client does not report the swing of a use: the instance does.
    place(&mut ann, "stone", [3, 62, 0], 1).await;
    let got = seen(&mut bob, 500).await;
    assert!(swung(&got), "{got:?}");
    let own = seen(&mut ann, 300).await;
    assert!(!swung(&own), "{own:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_cracks_grow_while_a_player_mines_and_go_when_it_stops() {
    let instance = start(&world("survival", 0.5, None), "dirt").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    seen(&mut bob, 500).await;
    let at = [2, 62, 0];

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, at, 1).await;
    let got = seen(&mut bob, 400).await;
    let grown = stages(&got);
    assert!(grown.len() > 2, "{got:?}");
    assert!(
        grown.windows(2).all(|w| w[0] < w[1] && w[1] <= 9),
        "{grown:?}"
    );

    dig(&mut ann, PlayerActionKind::AbortDestroyBlock, at, 2).await;
    let got = seen(&mut bob, 500).await;
    assert!(
        matches!(stages(&got).last(), Some(10..)),
        "no end of the cracks: {got:?}"
    );
    assert!(stages(&seen(&mut ann, 300).await).is_empty());
    instance.shutdown().await;
}
