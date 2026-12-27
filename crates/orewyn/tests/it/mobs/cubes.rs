//! Slimes and magma cubes: a client sees them jump at it and is hurt by their touch, sees a
//! dying one split, and gets slime balls of the smallest.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use common::building::{joined, start};

use crate::mobs_hurt::{config, hunt, next, spawned};

/// The metadata of the size of a slime or magma cube.
const SIZE: u8 = 18;
/// The metadata of a custom name.
const NAME: u8 = 2;

/// Ann in survival on normal, in a world with the `extra` config where nothing else spawns.
async fn pit(extra: &str) -> (Instance, TestClient) {
    let config = format!("{}{extra}", config(None));
    let instance = start(&config, "stone").await;
    let ann = joined(&instance, "Ann").await;
    instance.command("difficulty normal");
    instance.command("gamerule spawn_mobs false");
    (instance, ann)
}

/// Summons a `kind` with the `data` at `at`, and returns what Ann saw and its ID.
async fn summon(
    instance: &Instance,
    ann: &mut TestClient,
    kind: &str,
    at: &str,
    data: &str,
) -> (Vec<Other>, i32) {
    instance.command(&format!("summon {kind} {at} {data}"));
    let mut seen = next(ann, |s| !spawned(s, kind).is_empty()).await;
    seen.extend(ann.others_for(Duration::from_millis(200)).await.unwrap());
    let id = spawned(&seen, kind)[0];
    (seen, id)
}

async fn health_reaches(ann: &mut TestClient, health: f32) {
    let deadline = Instant::now() + Duration::from_secs(60);
    let mut seen = Vec::new();
    while !seen.contains(&Fought::Health(health)) {
        assert!(Instant::now() < deadline, "{seen:#?}");
        seen.extend(ann.fought_for(Duration::from_millis(100)).await.unwrap());
    }
}

fn size_of(seen: &[Other], mob: i32) -> Option<i32> {
    seen.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == mob => values.iter().find_map(|(i, v)| match v {
            EntityDataValue::Int { value } if *i == SIZE => Some(value.0),
            _ => None,
        }),
        _ => None,
    })
}

/// Whether `mob` shows a custom name.
fn named(seen: &[Other], mob: i32) -> bool {
    seen.iter().any(|o| {
        matches!(o, Other::Described { id, values } if *id == mob
            && values.iter().any(|(i, _)| *i == NAME))
    })
}

fn removed(seen: &[Other], mob: i32) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&mob)))
}

#[tokio::test]
async fn a_slime_jumps_at_a_player_and_hurts_by_its_size() {
    for (data, health) in [("{Size:1}", 18.0), ("{Size:3}", 16.0)] {
        let (instance, mut ann) = pit("").await;
        summon(&instance, &mut ann, "slime", "7.5 63 0.5", data).await;
        health_reaches(&mut ann, health).await;
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_magma_cube_of_the_smallest_size_hurts() {
    let (instance, mut ann) = pit("").await;
    summon(&instance, &mut ann, "magma_cube", "3.5 63 0.5", "{Size:0}").await;
    health_reaches(&mut ann, 17.0).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn the_smallest_slime_touches_without_harm() {
    let (instance, mut ann) = pit("").await;
    summon(&instance, &mut ann, "slime", "1.5 63 0.5", "{Size:0}").await;
    let seen = ann.fought_for(Duration::from_secs(5)).await.unwrap();
    let hurt = seen
        .iter()
        .any(|f| matches!(f, Fought::Health(h) if *h < 20.0));
    assert!(!hurt, "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dead_slime_splits_into_slimes_of_half_its_size() {
    let (instance, mut ann) = pit("").await;
    instance.command("gamemode creative Ann");
    let (seen, big) = summon(
        &instance,
        &mut ann,
        "slime",
        "3.5 63 0.5",
        "{Size:3,CustomName:\"Bob\"}",
    )
    .await;
    assert_eq!(size_of(&seen, big), Some(4), "{seen:#?}");

    instance.command("give Ann netherite_sword");
    let mut seen = hunt("slime", &instance, &mut ann, big).await;
    seen.extend(ann.others_for(Duration::from_secs(1)).await.unwrap());
    let children = spawned(&seen, "slime");
    assert!((2..=4).contains(&children.len()), "{seen:#?}");
    for child in children {
        assert_eq!(size_of(&seen, child), Some(2), "{seen:#?}");
        // The name goes on to each of them.
        assert!(named(&seen, child), "{seen:#?}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn the_smallest_slimes_leave_slime_balls_and_do_not_split() {
    let (instance, mut ann) = pit("").await;
    instance.command("gamemode creative Ann");
    // One in three leaves no ball, so kill until one does.
    let mut dropped = false;
    for _ in 0..15 {
        let (_, small) = summon(&instance, &mut ann, "slime", "3.5 63 0.5", "{Size:0}").await;
        let mut seen = hunt("slime", &instance, &mut ann, small).await;
        seen.extend(ann.others_for(Duration::from_millis(500)).await.unwrap());
        assert!(spawned(&seen, "slime").is_empty(), "{seen:#?}");
        dropped = !spawned(&seen, "item").is_empty();
        if dropped {
            break;
        }
    }
    assert!(dropped);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_new_slime_has_one_of_the_three_sizes() {
    let (instance, mut ann) = pit("").await;
    instance.command("gamemode creative Ann");
    let mut sizes = std::collections::BTreeSet::new();
    for _ in 0..24 {
        let (seen, slime) = summon(&instance, &mut ann, "slime", "3.5 63 0.5", "").await;
        // The smallest size is the default, which is not sent.
        sizes.insert(size_of(&seen, slime).unwrap_or(1));
        instance.command("tp @e[type=slime] 3.5 -100 0.5");
        next(&mut ann, |s| removed(s, slime)).await;
    }
    assert!(sizes.iter().all(|s| [1, 2, 4].contains(s)), "{sizes:?}");
    assert!(sizes.len() > 1, "{sizes:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_slime_that_is_turned_off_hurts_nobody() {
    let off = "\n[plugins]\n\"vanilla:mobs/slime\" = false\n";
    let (instance, mut ann) = pit(off).await;
    summon(&instance, &mut ann, "slime", "3.5 63 0.5", "{Size:3}").await;
    let seen = ann.fought_for(Duration::from_secs(5)).await.unwrap();
    let hurt = seen
        .iter()
        .any(|f| matches!(f, Fought::Health(h) if *h < 20.0));
    assert!(!hurt, "{seen:#?}");
    instance.shutdown().await;
}
