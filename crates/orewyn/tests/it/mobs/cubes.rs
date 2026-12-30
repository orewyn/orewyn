//! Slimes and magma cubes: a client sees them jump at it and is hurt by their touch, sees a
//! dying one split, and gets slime balls of the smallest.

use crate::common::clock::hurry;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use common::building::{joined, start};
use common::mobs::removed;
use common::worlds::{none_in, watch};

use super::zombies::health_reaches;
use crate::mobs_hurt::{config, hunt, next, spawned, until};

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
    // With all that the client is told of it as it appears.
    let seen = watch(instance, ann, |s| !spawned(s, kind).is_empty()).await;
    let id = spawned(&seen, kind)[0];
    (seen, id)
}

/// Fails a test in which Ann is hurt in the next five seconds.
async fn unhurt(ann: &mut TestClient) {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let hurt = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
    none_in(ann, 5_000, read, hurt).await;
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

#[tokio::test]
async fn a_slime_jumps_at_a_player_and_hurts_by_its_size() {
    hurry();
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
    hurry();
    let (instance, mut ann) = pit("").await;
    summon(&instance, &mut ann, "slime", "1.5 63 0.5", "{Size:0}").await;
    unhurt(&mut ann).await;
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
    until(&mut ann, &mut seen, |s| spawned(s, "slime").len() >= 2).await;
    seen.extend(watch(&instance, &mut ann, |_: &[Other]| true).await);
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
        seen.extend(watch(&instance, &mut ann, |_: &[Other]| true).await);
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
    hurry();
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
    unhurt(&mut ann).await;
    instance.shutdown().await;
}
