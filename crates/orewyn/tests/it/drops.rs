//! Items that players drop: they lie in the world, merge and are picked up (ADR-0260).

mod harm;
mod water;

use crate::common;
use crate::common::clock;

use std::time::Duration;

use common::answers::seen_until;
use common::building::{dig, item, joined, seen_until_ack, start, state, world};
use common::inventory::{Player, some};
use common::worlds::{nothing_for, seen};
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
    seen_until(&mut ann, |got| carried(got) == Some(5)).await;
    (instance, ann)
}

/// What the client sees until it is shown a stack of `count`, and that stack's entity.
/// Resting items look for each other every 40 ticks, and ticks take longer on a busy machine.
async fn until_merged(client: &mut TestClient, count: i32) -> (Vec<Seen>, i32) {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut got = Vec::new();
    loop {
        got.extend(seen(client, 100).await);
        if let Some((id, _)) = stacks(&got).into_iter().find(|s| s.1 == count) {
            return (got, id);
        }
        assert!(clock::now() < deadline, "no merged stack: {got:?}");
    }
}

#[tokio::test]
async fn dropped_diamonds_merge_and_are_picked_up_again() {
    let (instance, mut ann) = with_diamonds("survival").await;
    dig(&mut ann, PlayerActionKind::DropItem, [0, 0, 0], 0).await;
    let one = |got: &[Seen]| stacks(got).iter().any(|s| s.1 == 1);
    let got = seen_until(&mut ann, |got| carried(got) == Some(4) && one(got)).await;
    assert_eq!(carried(&got), Some(4), "{got:?}");
    assert!(stacks(&got).iter().any(|s| s.1 == 1), "{got:?}");

    dig(&mut ann, PlayerActionKind::DropAllItems, [0, 0, 0], 0).await;
    let (got, id) = until_merged(&mut ann, 5).await;
    assert_eq!(carried(&got), Some(0), "{got:?}");

    // Thrown items lie out of reach until the player walks to them.
    ann.move_to(0.5, 63.0, 3.0).await.unwrap();
    let taken = |got: &[Seen]| {
        got.iter()
            .any(|s| matches!(s, Seen::Dropped(Dropped::Taken(item, _, 5)) if *item == id))
    };
    let got = seen_until(&mut ann, |got| taken(got) && carried(got) == Some(5)).await;
    assert!(taken(&got), "{got:?}");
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
    ann.until(|p| p.own.total(item("diamond")) == 5).await;
    instance.command("gamemode spectator Ann");
    ann.until(|p| p.heard.mode == Some(3)).await;
    // Takes the stack of the first hotbar slot, then clicks outside the window.
    ann.click(0, 36, 0, ContainerInput::Pickup).await;
    ann.click(0, -999, 0, ContainerInput::Pickup).await;
    ann.click(0, 36, 1, ContainerInput::Throw).await;
    ann.client.request_statistics().await.unwrap();
    let answered = |got: &[Seen]| got.iter().any(|s| matches!(s, Seen::Statistics(_)));
    let got = seen_until(&mut ann.client, answered).await;
    assert!(answered(&got), "{got:?}");
    assert_eq!(stacks(&got), [], "{got:?}");
    ann.take(got);
    nothing_for(&mut ann.client, 500, |s| {
        matches!(s, Seen::Dropped(Dropped::Item(..)))
    })
    .await;
    ann.stays(300, |p| p.own.total(item("diamond")) == 5).await;
    instance.shutdown().await;
}

/// Nor by the key that swaps the hands (#1944).
#[tokio::test]
async fn a_spectator_swaps_nothing_between_hands() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = Player::new(joined(&instance, "Ann").await);
    instance.command("give Ann diamond 5");
    let diamonds = some("diamond", 5);
    ann.until(|p| p.own.at(36) == diamonds).await;
    instance.command("gamemode spectator Ann");
    ann.until(|p| p.heard.mode == Some(3)).await;
    ann.client.swap_hands().await.unwrap();
    ann.synced().await;
    // The first hotbar slot keeps them; the off hand, slot 45, gets none.
    ann.stays(500, |p| (p.own.at(36), p.own.at(45)) == (diamonds, None))
        .await;
    instance.shutdown().await;
}
