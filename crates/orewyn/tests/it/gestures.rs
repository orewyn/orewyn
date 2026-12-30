//! A client sees what another player holds and wears, its arm swings and the cracks in the block
//! that it mines (ADR-0260).

use crate::common;

use common::building::{HOTBAR, dig, item, joined, place, seen_until_ack, start, world};
use common::mobs::spawned;
use common::worlds::{join, others_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::PlayerActionKind;
use orewyn::tools::testclient::{Other, TestClient};

const MAIN_HAND: u8 = 0;
const OFF_HAND: u8 = 1;
const HEAD: u8 = 5;
/// The head and off hand slots of the inventory window.
const HELMET: i16 = 5;
const OFF: i16 = 45;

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

/// The entities whose main arm `of` saw swing.
fn swings(of: &[Other]) -> Vec<i32> {
    of.iter()
        .filter_map(|o| match o {
            Other::Swung {
                id,
                off_hand: false,
                ..
            } => Some(*id),
            _ => None,
        })
        .collect()
}

/// What `bob` sees up to what `done` waits for, and then up to a swing of Ann: what was
/// sent to it before that swing has arrived by then.
async fn then_swing(
    ann: &mut TestClient,
    bob: &mut TestClient,
    done: impl Fn(&[Other]) -> bool,
) -> Vec<Other> {
    let mut got = others_until(bob, done).await;
    ann.swing().await.unwrap();
    got.extend(others_until(bob, |of| !swings(of).is_empty()).await);
    got
}

/// Bob and then Ann in the world, once Bob sees Ann.
async fn watched(instance: &Instance) -> (TestClient, TestClient) {
    let mut bob = joined(instance, "Bob").await;
    let ann = joined(instance, "Ann").await;
    let got = others_until(&mut bob, |of| spawned(of, "player") > 0).await;
    assert!(spawned(&got, "player") > 0, "{got:?}");
    (ann, bob)
}

#[tokio::test]
async fn others_see_what_a_player_holds_and_wears() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.set_creative_slot(HOTBAR, item("stone")).await.unwrap();
    ann.set_creative_slot(HELMET, item("iron_helmet"))
        .await
        .unwrap();
    // An answer to what changes nothing: the instance has taken the two slots by then.
    dig(&mut ann, PlayerActionKind::AbortDestroyBlock, [2, 62, 0], 1).await;
    seen_until_ack(&mut ann, 1).await;

    // Who comes later sees what is already there. Waiting for chunks would drop the news.
    let (mut bob, _) = join(&instance, "Bob").await;
    let dressed = |of: &[Other]| !worn(of, MAIN_HAND).is_empty() && !worn(of, HEAD).is_empty();
    let got = then_swing(&mut ann, &mut bob, dressed).await;
    assert_eq!(worn(&got, MAIN_HAND), [Some(item("stone"))], "{got:?}");
    assert_eq!(worn(&got, HEAD), [Some(item("iron_helmet"))], "{got:?}");
    assert_eq!(worn(&got, OFF_HAND), [], "{got:?}");

    ann.select_slot(1).await.unwrap();
    let changed = |of: &[Other]| !worn(of, MAIN_HAND).is_empty();
    let got = then_swing(&mut ann, &mut bob, changed).await;
    assert_eq!(worn(&got, MAIN_HAND), [None], "{got:?}");
    assert_eq!(worn(&got, HEAD), [], "only what changed: {got:?}");

    ann.set_creative_slot(OFF, item("torch")).await.unwrap();
    let got = others_until(&mut bob, |of| !worn(of, OFF_HAND).is_empty()).await;
    assert_eq!(worn(&got, OFF_HAND), [Some(item("torch"))], "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_a_swing_and_the_arm_that_placed_a_block() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let (mut ann, mut bob) = watched(&instance).await;
    let swung = |of: &[Other]| !swings(of).is_empty();

    ann.swing().await.unwrap();
    let got = others_until(&mut bob, swung).await;
    assert!(swung(&got), "{got:?}");
    let ann_id = swings(&got)[0];

    // The client does not report the swing of a use: the instance does.
    place(&mut ann, "stone", [3, 62, 0], 1).await;
    let got = others_until(&mut bob, swung).await;
    assert!(swung(&got), "{got:?}");
    // Ann would see a swing of her own before the later one of Bob.
    bob.swing().await.unwrap();
    let others = |of: &[Other]| swings(of).iter().any(|&id| id != ann_id);
    let own = others_until(&mut ann, others).await;
    assert!(others(&own) && !swings(&own).contains(&ann_id), "{own:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn others_see_cracks_grow_while_a_player_mines_and_go_when_it_stops() {
    let instance = start(&world("survival", 0.5, None), "dirt").await;
    let (mut ann, mut bob) = watched(&instance).await;
    let at = [2, 62, 0];

    dig(&mut ann, PlayerActionKind::StartDestroyBlock, at, 1).await;
    let got = others_until(&mut bob, |of| stages(of).len() > 2).await;
    let grown = stages(&got);
    assert!(grown.len() > 2, "{got:?}");
    assert!(
        grown.windows(2).all(|w| w[0] < w[1] && w[1] <= 9),
        "{grown:?}"
    );

    dig(&mut ann, PlayerActionKind::AbortDestroyBlock, at, 2).await;
    let ended = |of: &[Other]| matches!(stages(of).last(), Some(10..));
    let got = others_until(&mut bob, ended).await;
    assert!(ended(&got), "no end of the cracks: {got:?}");
    // Ann would see cracks of her own before the later swing of Bob.
    bob.swing().await.unwrap();
    let own = others_until(&mut ann, |of| !swings(of).is_empty()).await;
    assert!(
        !swings(&own).is_empty() && stages(&own).is_empty(),
        "{own:?}"
    );
    instance.shutdown().await;
}
