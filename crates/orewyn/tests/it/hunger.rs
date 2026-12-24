//! Hunger as a client sees it: sprinting costs food, food heals, eating feeds, starving
//! hurts and the difficulty is the world's (issue #198).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{Difficulty, InteractionHand};
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use crate::common;
use common::building::{joined, start, world};
use common::worlds::{join, seen};

/// A sprinter on stone whose top is at y = 63.
async fn sprinter(extra: &str) -> (Instance, TestClient) {
    let config = format!("{}{extra}", world("survival", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    watch(&mut ann, 200).await;
    ann.sprint(true).await.unwrap();
    (instance, ann)
}

async fn watch(client: &mut TestClient, ms: u64) -> Vec<Fought> {
    client.fought_for(Duration::from_millis(ms)).await.unwrap()
}

/// Sprints far along x and back, one move a tick, so each move costs the most exhaustion.
async fn sprint(client: &mut TestClient, moves: usize) -> Vec<Fought> {
    let mut got = Vec::new();
    for i in 0..moves {
        let x = if i % 2 == 0 { 1000.5 } else { 0.5 };
        client.move_to(x, 63.0, 0.5).await.unwrap();
        got.extend(watch(client, 600).await);
    }
    got
}

fn last_food(got: &[Fought]) -> Option<(i32, f32)> {
    got.iter().rev().find_map(|f| match f {
        Fought::Food { food, saturation } => Some((*food, *saturation)),
        _ => None,
    })
}

#[tokio::test]
async fn sprinting_takes_saturation_then_food_and_eating_gives_them_back() {
    let (instance, mut ann) = sprinter("").await;
    // One move of 1000 blocks costs the most exhaustion there is: all saturation and some food.
    let got = sprint(&mut ann, 1).await;
    let (food, saturation) = last_food(&got).unwrap_or_else(|| panic!("no food: {got:?}"));
    assert!(food < 20 && saturation == 0.0, "{got:?}");

    instance.command("give Ann bread 2");
    ann.sprint(false).await.unwrap();
    watch(&mut ann, 1_000).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    // Eating takes 32 ticks.
    let got = watch(&mut ann, 3_000).await;
    let (after, saturation) = last_food(&got).unwrap_or_else(|| panic!("no bread: {got:?}"));
    assert!(after > food && saturation > 0.0, "{food} {after} {got:?}");
    assert!(got.contains(&Fought::Consumed), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn letting_go_of_the_food_ends_the_meal() {
    let (instance, mut ann) = sprinter("").await;
    instance.command("give Ann golden_apple");
    watch(&mut ann, 500).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    watch(&mut ann, 500).await;
    ann.release_use_item(2).await.unwrap();
    let got = watch(&mut ann, 2_000).await;
    assert_eq!(last_food(&got), None, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn hard_starves_a_player_and_peaceful_feeds_it() {
    let (instance, mut ann) = sprinter("difficulty = \"hard\"\n").await;
    // 25 points of saturation and food, up to 10 a move.
    let got = sprint(&mut ann, 3).await;
    assert_eq!(last_food(&got), Some((0, 0.0)), "{got:?}");
    let got = watch(&mut ann, 5_000).await;
    assert!(got.contains(&Fought::Health(19.0)), "{got:?}");

    ann.sprint(false).await.unwrap();
    instance.command("difficulty peaceful");
    let got = watch(&mut ann, 3_000).await;
    assert!(
        got.contains(&Fought::Difficulty(Difficulty::Peaceful)),
        "{got:?}"
    );
    assert!(got.contains(&Fought::Health(20.0)), "{got:?}");
    assert!(last_food(&got).is_some_and(|(food, _)| food > 0), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_comes_back_as_hungry_as_it_left() {
    let dir = tempfile::tempdir().unwrap();
    let config = world("survival", 0.5, Some(&dir.path().join("world")));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    watch(&mut ann, 200).await;
    ann.sprint(true).await.unwrap();
    let got = sprint(&mut ann, 1).await;
    assert!(last_food(&got).is_some_and(|(f, _)| f < 20), "{got:?}");
    drop(ann);
    tokio::time::sleep(Duration::from_millis(500)).await;

    let (mut ann, _) = join(&instance, "Ann").await;
    // It is put where it left, and its moves count once it says so.
    let got = seen(&mut ann, 1_000).await;
    let id = got
        .iter()
        .find_map(|s| match s {
            Seen::Teleport { id, .. } => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no teleport: {got:?}"));
    ann.confirm_teleport(id, (1000.5, 63.0, 0.5)).await.unwrap();
    // Any change shows the whole of it again.
    ann.sprint(true).await.unwrap();
    // The player is still 1000 blocks out, so the second move is the one that costs.
    let got = sprint(&mut ann, 2).await;
    // A fed player would still have at least 16.
    assert!(last_food(&got).is_some_and(|(f, _)| f < 14), "{got:?}");
    instance.shutdown().await;
}
