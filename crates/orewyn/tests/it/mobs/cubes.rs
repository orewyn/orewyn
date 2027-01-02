//! Slimes: a client sees a dying one split, and gets slime balls of the smallest. A sulfur cube
//! shows the size of its age.

use crate::common::clock::hurry;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::common::scene::{gamemode, give, start, teleport};
use common::building::joined;
use common::mobs::removed;
use common::worlds::watch;

use crate::mobs_hurt::{config, hunt, next, spawned, until};

/// The metadata of the size of a slime or magma cube.
const SIZE: u8 = 18;
/// The metadata of the health of a living entity.
const HEALTH: u8 = 9;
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

fn size_of(seen: &[Other], mob: i32) -> Option<i32> {
    seen.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == mob => values.iter().find_map(|(i, v)| match v {
            EntityDataValue::Int { value } if *i == SIZE => Some(value.0),
            _ => None,
        }),
        _ => None,
    })
}

fn health_of(seen: &[Other], mob: i32) -> Option<f32> {
    seen.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == mob => values.iter().find_map(|(i, v)| match v {
            EntityDataValue::Float { value } if *i == HEALTH => Some(*value),
            _ => None,
        }),
        _ => None,
    })
}

/// Ann hits `mob`, which stands at `at`, once with the empty hand. Returns what she saw up to
/// the health that it then has.
async fn punched(instance: &Instance, ann: &mut TestClient, mob: i32, at: [f64; 3]) -> Vec<Other> {
    teleport(instance, "Ann", at);
    let mut seen = watch(instance, ann, |_: &[Other]| true).await;
    ann.attack(mob).await.unwrap();
    until(ann, &mut seen, |s| health_of(s, mob).is_some()).await;
    seen
}

/// Whether `mob` shows a custom name.
fn named(seen: &[Other], mob: i32) -> bool {
    seen.iter().any(|o| {
        matches!(o, Other::Described { id, values } if *id == mob
            && values.iter().any(|(i, _)| *i == NAME))
    })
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

/// As vanilla: a new one is grown, of size 2, but one summoned with data has the size that the
/// data says, and one that grows up gets size 2.
#[tokio::test]
async fn a_grown_sulfur_cube_is_of_size_two() {
    let (instance, mut ann) = pit("").await;
    let (seen, new) = summon(&instance, &mut ann, "sulfur_cube", "3.5 63 0.5", "").await;
    assert_eq!(size_of(&seen, new), Some(2), "{seen:#?}");

    let data = "{Age:-40}";
    let (mut seen, young) = summon(&instance, &mut ann, "sulfur_cube", "6.5 63 0.5", data).await;
    assert_ne!(size_of(&seen, young), Some(2), "{seen:#?}");
    until(&mut ann, &mut seen, |s| size_of(s, young) == Some(2)).await;
    instance.shutdown().await;
}

/// As vanilla: a sulfur cube has 4 health times its size, and one that grows up has all of it.
#[tokio::test]
async fn a_sulfur_cube_has_the_health_of_its_size() {
    let (instance, mut ann) = pit("").await;
    gamemode(&instance, "Ann", "creative");
    let (_, grown) = summon(&instance, &mut ann, "sulfur_cube", "3.5 63 0.5", "").await;
    let seen = punched(&instance, &mut ann, grown, [3.5, 63.0, 0.5]).await;
    assert_eq!(health_of(&seen, grown), Some(7.0), "{seen:#?}");

    let data = "{Age:-100}";
    let (_, young) = summon(&instance, &mut ann, "sulfur_cube", "6.5 63 0.5", data).await;
    let mut seen = punched(&instance, &mut ann, young, [6.5, 63.0, 0.5]).await;
    assert_eq!(health_of(&seen, young), Some(3.0), "{seen:#?}");
    until(&mut ann, &mut seen, |s| health_of(s, young) == Some(8.0)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dead_grown_sulfur_cube_splits_into_two_young_ones() {
    let (instance, mut ann) = pit("").await;
    gamemode(&instance, "Ann", "creative");
    let (_, grown) = summon(&instance, &mut ann, "sulfur_cube", "3.5 63 0.5", "").await;
    give(&instance, "Ann", "netherite_sword", 1);
    let mut seen = hunt("sulfur_cube", &instance, &mut ann, grown).await;
    until(&mut ann, &mut seen, |s| {
        spawned(s, "sulfur_cube").len() >= 2
    })
    .await;
    seen.extend(watch(&instance, &mut ann, |_: &[Other]| true).await);
    let children = spawned(&seen, "sulfur_cube");
    assert_eq!(children.len(), 2, "{seen:#?}");
    for child in children {
        assert_eq!(size_of(&seen, child), Some(1), "{seen:#?}");
    }
    instance.shutdown().await;
}
