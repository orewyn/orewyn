//! The donkeys of `test:herd`: a client is thrown off until the plugin says that one is tamed,
//! finds it its own again after a restart, sees and rides each at its own speed, and breeds a
//! foal with values from both parents.

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use super::{appears, click, empty_hand, hold, refused, riders, seen_at, until_seen};
use crate::common::building::registry_id;
use crate::common::logs;
use crate::common::plugins::{self, Dir};
use crate::common::worlds::{entity_kind, join, others_until};

/// The entity events of a rider who is thrown off a wild mount, and of a mount that is tamed.
const SMOKE: i8 = 6;
const HEARTS: i8 = 7;
/// The flags of a horse and its kin, and the bit of a tamed one.
const FLAGS: u8 = 18;
const TAMED: i8 = 0x02;
/// West and east of where the plugin gives slow and fast donkeys.
const SLOW: (f64, f64, f64) = (3.5, 63.0, 0.5);
const FAST: (f64, f64, f64) = (5.5, 63.0, 0.5);

fn config(world: Option<&Path>) -> String {
    let saved = world.map_or_else(String::new, |dir| {
        format!("path = {:?}\n", dir.to_string_lossy())
    });
    format!(
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\ngame-mode = \"creative\"\n\
         generator = \"test:flat\"\nphysics = \"vanilla:physics\"\nmobs = \"test:herd\"\n\
         spawn = [0.5, 63.0, 0.5]\n{saved}"
    )
}

async fn start(dir: &Dir, world: Option<&Path>) -> (Instance, TestClient) {
    let instance = plugins::start(dir, &config(world)).await;
    logs::capture();
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

fn packages() -> Dir {
    plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"])
}

fn donkeys(got: &[Other]) -> impl Iterator<Item = i32> {
    let wanted = entity_kind("donkey");
    got.iter().filter_map(move |o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    })
}

/// The values of `attribute` that the client was last told of `mob`.
fn value(got: &[Other], mob: i32, attribute: &str) -> Option<f64> {
    let wanted = registry_id("attribute", attribute);
    got.iter().rev().find_map(|o| match o {
        Other::Attributed { id, values } if *id == mob => {
            values.iter().find(|(a, _)| *a == wanted).map(|(_, v)| *v)
        }
        _ => None,
    })
}

fn has(got: &[Other], mob: i32, [speed, jump, health]: [f64; 3]) -> bool {
    let near = |name, wanted: f64| value(got, mob, name).is_some_and(|v| (v - wanted).abs() < 1e-6);
    near("movement_speed", speed) && near("jump_strength", jump) && near("max_health", health)
}

fn tamed(got: &[Other], mob: i32) -> bool {
    got.iter().any(|o| match o {
        Other::Described { id, values } if *id == mob => values
            .iter()
            .any(|v| matches!(v, (FLAGS, EntityDataValue::Byte { value }) if value & TAMED != 0)),
        _ => false,
    })
}

/// Spawns a donkey at `at`, and gives its ID once the client knows its values.
async fn summon(
    instance: &Instance,
    ann: &mut TestClient,
    (x, y, z): (f64, f64, f64),
    values: [f64; 3],
) -> i32 {
    instance.command(&format!("summon donkey {x} {y} {z} {{}}"));
    let done = |got: &[Other]| donkeys(got).any(|d| has(got, d, values));
    let got = others_until(ann, done).await;
    donkeys(&got).find(|&d| has(&got, d, values)).unwrap()
}

/// Gets on the wild `donkey` bare-handed and tames it with sugar.
async fn tame(ann: &mut TestClient, donkey: i32) {
    empty_hand(ann).await;
    click(ann, donkey).await;
    riders(ann, donkey, 1).await;
    hold(ann, "sugar").await;
    until_seen(ann, |got| {
        got.contains(&Other::Signalled(donkey, HEARTS)) && tamed(got, donkey)
    })
    .await;
}

async fn saddle(ann: &mut TestClient, donkey: i32) {
    hold(ann, "saddle").await;
    click(ann, donkey).await;
    until_seen(ann, |got| {
        got.iter()
            .any(|o| matches!(o, Other::Equipped { id, .. } if *id == donkey))
    })
    .await;
    empty_hand(ann).await;
}

/// Each file under `dir` with its size.
fn files(dir: &Path) -> Vec<(String, u64)> {
    let mut found = Vec::new();
    for entry in std::fs::read_dir(dir).into_iter().flatten().flatten() {
        let path = entry.path();
        if path.is_dir() {
            found.extend(files(&path));
        } else {
            let size = entry.metadata().map_or(0, |m| m.len());
            found.push((path.to_string_lossy().into_owned(), size));
        }
    }
    found
}

#[tokio::test]
async fn a_wild_donkey_throws_its_rider_until_tamed_and_stays_theirs_after_a_restart() {
    let dir = packages();
    let saved = tempfile::tempdir().unwrap();
    let world = saved.path().join("world");
    let (instance, mut ann) = start(&dir, Some(&world)).await;
    let donkey = summon(&instance, &mut ann, SLOW, [0.1, 0.5, 15.0]).await;

    // A wild one takes no saddle.
    hold(&mut ann, "saddle").await;
    click(&mut ann, donkey).await;
    let got = ann.others_for(Duration::from_millis(500)).await.unwrap();
    assert!(
        !got.iter().any(|o| matches!(o, Other::Equipped { .. })),
        "{got:?}"
    );

    empty_hand(&mut ann).await;
    click(&mut ann, donkey).await;
    riders(&mut ann, donkey, 1).await;
    hold(&mut ann, "stick").await;
    until_seen(&mut ann, |got| {
        got.contains(&Other::Signalled(donkey, SMOKE))
    })
    .await;

    tame(&mut ann, donkey).await;
    saddle(&mut ann, donkey).await;
    // East of the line, so that a mind that had lost its values would give it others.
    let (mut bob, _) = join(&instance, "Bob").await;
    appears(&mut bob, donkey).await;
    let east = (5.0, SLOW.1, SLOW.2);
    ann.move_vehicle(east, -90.0).await.unwrap();
    seen_at(&mut bob, donkey, east).await;
    instance.command("tp @e[type=donkey] 5.0 63 0.5");
    bob.others_for(Duration::from_secs(1)).await.unwrap();
    instance.shutdown().await;
    let stored = files(&world);

    let (instance, mut ann) = start(&dir, Some(&world)).await;
    let back = |got: &[Other]| donkeys(got).any(|d| tamed(got, d) && has(got, d, [0.1, 0.5, 15.0]));
    let got = others_until(&mut ann, back).await;
    instance.command("tp @e[type=donkey] 5.0 63 0.5");
    let after = ann.others_for(Duration::from_secs(1)).await.unwrap();
    assert!(
        back(&got),
        "{got:?}\n{after:?}\n{stored:?}\n{:?}\n{:#?}",
        files(&world),
        logs::lines()
    );
    // Only the owner of a tamed animal is told how it died.
    instance.command("kill @e[type=donkey]");
    let told = ann.fought_for(Duration::from_secs(2)).await.unwrap();
    assert!(
        told.iter().any(|f| matches!(f, Fought::Translated(_))),
        "{told:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn each_donkey_is_as_fast_as_its_plugin_made_it() {
    let dir = packages();
    let (instance, mut ann) = start(&dir, None).await;
    let slow = summon(&instance, &mut ann, SLOW, [0.1, 0.5, 15.0]).await;
    let fast = summon(&instance, &mut ann, FAST, [0.3, 1.0, 30.0]).await;
    let (mut bob, _) = join(&instance, "Bob").await;
    appears(&mut bob, fast).await;

    // Six blocks at once are too far for the slow one, and not for the fast one.
    tame(&mut ann, slow).await;
    saddle(&mut ann, slow).await;
    let back = refused(&mut ann, (SLOW.0, SLOW.1, SLOW.2 + 6.0)).await;
    assert!((back.2 - SLOW.2).abs() < 0.01, "{back:?}");
    // A teleport takes her off, and beside the other.
    instance.command("tp Ann 5.5 63 -1.5");
    riders(&mut ann, slow, 0).await;

    tame(&mut ann, fast).await;
    saddle(&mut ann, fast).await;
    // Further than the 0.2 of the type allows, and not than its own 0.3.
    let there = (FAST.0, FAST.1, FAST.2 + 8.0);
    ann.move_vehicle(there, -90.0).await.unwrap();
    until_seen(&mut bob, |got| {
        got.iter().any(|o| {
            matches!(o, Other::Moved { id, position, .. } if *id == fast && (position.2 - there.2).abs() < 0.01)
        })
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_foal_has_values_between_those_of_its_parents() {
    let dir = packages();
    let (instance, mut ann) = start(&dir, None).await;
    let slow = summon(&instance, &mut ann, SLOW, [0.1, 0.5, 15.0]).await;
    let fast = summon(&instance, &mut ann, FAST, [0.3, 1.0, 30.0]).await;
    // A tamed parent, whose foal the rules of the plugin have born wild all the same.
    tame(&mut ann, slow).await;
    instance.command("tp Ann 4.5 63 -1.5");
    riders(&mut ann, slow, 0).await;
    hold(&mut ann, "golden_carrot").await;
    click(&mut ann, slow).await;
    click(&mut ann, fast).await;
    let born = |got: &[Other]| donkeys(got).any(|d| has(got, d, [0.2, 0.75, 22.5]));
    let got = others_until(&mut ann, born).await;
    let foal = donkeys(&got).find(|&d| has(&got, d, [0.2, 0.75, 22.5]));
    assert!(foal.is_some_and(|foal| !tamed(&got, foal)), "{got:?}");
    instance.shutdown().await;
}
