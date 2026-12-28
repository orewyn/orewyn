//! Items that players drop: they lie in the world, merge and are picked up (ADR-0260).

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use crate::common;

use std::time::{Duration, Instant};

use common::building::{dig, item, joined, seen_until_ack, start, state, world};
use common::inventory::{Player, some};
use common::worlds::seen;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{ContainerInput, PlayerActionKind};
use orewyn::tools::testclient::{Dropped, Seen, TestClient};

/// The diamonds in the player's own window, as last shown.
pub(crate) fn carried(got: &[Seen]) -> Option<i32> {
    got.iter().rev().find_map(|s| match s {
        Seen::Screen(s) if s.window == 0 => Some(s.total(item("diamond"))),
        _ => None,
    })
}

/// The counts that item entities were shown with, by entity.
fn stacks(got: &[Seen]) -> Vec<(i32, i32)> {
    got.iter()
        .filter_map(|s| match s {
            Seen::Dropped(Dropped::Item(id, stack)) => Some((*id, stack.count)),
            _ => None,
        })
        .collect()
}

async fn with_diamonds(mode: &str) -> (Instance, TestClient) {
    let instance = start(&world(mode, 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann diamond 5");
    seen(&mut ann, 300).await;
    (instance, ann)
}

/// What the client sees until it is shown a stack of `count`, and that stack's entity.
/// Resting items look for each other every 40 ticks, and ticks take longer on a busy machine.
async fn until_merged(client: &mut TestClient, count: i32) -> (Vec<Seen>, i32) {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut got = Vec::new();
    loop {
        got.extend(seen(client, 100).await);
        if let Some((id, _)) = stacks(&got).into_iter().find(|s| s.1 == count) {
            return (got, id);
        }
        assert!(Instant::now() < deadline, "no merged stack: {got:?}");
    }
}

#[tokio::test]
async fn dropped_diamonds_merge_and_are_picked_up_again() {
    let (instance, mut ann) = with_diamonds("survival").await;
    dig(&mut ann, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    let got = seen(&mut ann, 300).await;
    assert_eq!(carried(&got), Some(4), "{got:?}");
    assert!(stacks(&got).iter().any(|s| s.1 == 1), "{got:?}");

    dig(&mut ann, PlayerActionKind::DropAllItems, [0, 0, 0], 0).await;
    let (got, id) = until_merged(&mut ann, 5).await;
    assert_eq!(carried(&got), Some(0), "{got:?}");

    // Thrown items lie out of reach until the player walks to them.
    ann.move_to(0.5, 63.0, 3.0).await.unwrap();
    let got = seen(&mut ann, 2_500).await;
    let taken = got
        .iter()
        .any(|s| matches!(s, Seen::Dropped(Dropped::Taken(item, _, 5)) if *item == id));
    assert!(taken, "{got:?}");
    assert_eq!(carried(&got), Some(5), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_loot_chest_that_nobody_opened_spills_its_loot_when_broken() {
    let instance = start(&world("creative", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("setblock 2 63 0 chest{LootTable:\"minecraft:chests/simple_dungeon\"}");
    let chest = state("chest");
    ann.until(|p| p.client.block_at(2, 63, 0) == chest).await;
    dig(
        &mut ann.client,
        PlayerActionKind::StartDestroyBlock,
        [2, 63, 0],
        1,
    )
    .await;
    let got = seen_until_ack(&mut ann.client, 1).await;
    assert!(!stacks(&got).is_empty(), "{got:?}");
    instance.shutdown().await;
}

/// A spectator changes nothing by a click, as by the drop key (#1828).
#[tokio::test]
async fn a_spectator_throws_nothing_by_a_click() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann diamond 5");
    ann.wait(300).await;
    instance.command("gamemode spectator Ann");
    ann.wait(300).await;
    // Takes the stack of the first hotbar slot, then clicks outside the window.
    ann.click(0, 36, 0, ContainerInput::Pickup).await;
    ann.click(0, -999, 0, ContainerInput::Pickup).await;
    ann.click(0, 36, 1, ContainerInput::Throw).await;
    let got = seen(&mut ann.client, 500).await;
    assert_eq!(stacks(&got), [], "{got:?}");
    ann.wait(300).await;
    assert_eq!(ann.own.total(item("diamond")), 5);
    instance.shutdown().await;
}

/// Nor by the key that swaps the hands (#1944).
#[tokio::test]
async fn a_spectator_swaps_nothing_between_hands() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann diamond 5");
    ann.wait(300).await;
    instance.command("gamemode spectator Ann");
    ann.wait(300).await;
    ann.client.swap_hands().await.unwrap();
    ann.wait(500).await;
    // The first hotbar slot keeps them; the off hand, slot 45, gets none.
    let diamonds = some("diamond", 5);
    assert_eq!((ann.own.at(36), ann.own.at(45)), (diamonds, None));
    instance.shutdown().await;
}
