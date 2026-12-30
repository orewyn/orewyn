//! The mobs of a world run by a plugin (`test:herd`): a client sees its cows walk, sees all
//! of them again after many traps, sees the cows walk on while the sheep traps, and sees only
//! the mobs of its spawn lists appear by themselves.

mod becomes;
mod swimmers;

use crate::common::clock::{InGame, hurry};
use std::collections::BTreeSet;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::plugins;
use common::worlds::{entity_kind, join, others_nothing_for, others_until};

const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"creative\"\ngenerator = \"test:flat\"\nphysics = \"vanilla:physics\"\n\
    mobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n";

async fn herd() -> (Instance, TestClient) {
    herd_in(WORLD).await
}

async fn herd_in(world: &str) -> (Instance, TestClient) {
    let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
    let instance = plugins::start(&dir, world).await;
    common::logs::capture();
    let (ann, _) = join(&instance, "Ann").await;
    (instance, ann)
}

/// Summons `count` mobs of a kind side by side, and returns their IDs.
async fn summon(instance: &Instance, client: &mut TestClient, kind: &str, x: &[f64]) -> Vec<i32> {
    for x in x {
        instance.command(&format!("summon {kind} {x} 63 2.5"));
    }
    let wanted = entity_kind(kind);
    let spawned = |got: &[Other]| -> Vec<i32> {
        let of = |o: &Other| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        };
        got.iter().filter_map(of).collect()
    };
    let count = x.len();
    let got = others_until(client, |got| spawned(got).len() == count).await;
    spawned(&got)
}

/// Waits until the client has seen each of `mobs` move.
async fn walk(client: &mut TestClient, mobs: &[i32]) {
    others_until(client, |got| {
        let moved: BTreeSet<i32> = got
            .iter()
            .filter_map(|o| match o {
                Other::Moved { id, .. } => Some(*id),
                _ => None,
            })
            .collect();
        mobs.iter().all(|m| moved.contains(m))
    })
    .await;
}

#[tokio::test]
async fn the_cows_walk_on_while_the_sheep_trap_and_all_come_back_after_ten_traps() {
    hurry();
    let (instance, mut ann) = herd().await;
    let cows = summon(&instance, &mut ann, "cow", &[-3.5, -1.5, 1.5, 3.5]).await;
    walk(&mut ann, &cows).await;
    // The sheep's mind traps while Ann holds a stick, so it is tried again and again.
    let sheep = summon(&instance, &mut ann, "sheep", &[5.5, -5.5, 6.5, -6.5]).await;
    walk(&mut ann, &sheep).await;
    instance.command("give Ann stick");
    // Long enough for the first traps and some of the retries.
    ann.others_in(Duration::from_secs(8)).await.unwrap();
    walk(&mut ann, &cows).await;
    let lines = common::logs::lines();
    let alerted = |l: &String| l.contains("the mind of a mob traps");
    assert_eq!(
        lines.iter().filter(|l| alerted(l)).count(),
        sheep.len(),
        "{lines:#?}"
    );
    let trapped = |l: &&String| l.contains("trapped") || l.contains("the sheep saw a stick");
    assert!(lines.iter().filter(trapped).count() >= 10, "{lines:#?}");
    instance.command("clear Ann");
    ann.others_in(Duration::from_secs(1)).await.unwrap();
    walk(&mut ann, &[cows, sheep].concat()).await;
    drop(ann);
    instance.shutdown().await;
}

#[tokio::test]
async fn only_the_mobs_that_the_plugin_lists_spawn_by_themselves() {
    // Mobs appear more than 24 blocks away, so the client looks farther.
    let world = WORLD.replace("view-distance = 2", "view-distance = 5");
    let (instance, mut ann) = herd_in(&world).await;
    instance.command("gamerule advance_time false");
    instance.command("time set midnight");
    let husk = entity_kind("husk");
    let spawned = |o: &Other| match o {
        Other::Spawned { kind, .. } => Some(*kind),
        _ => None,
    };
    let mut got = others_until(&mut ann, |got| got.iter().any(|o| spawned(o) == Some(husk))).await;
    // Vanilla's lists of the plains would bring zombies, skeletons and others now.
    let other = |o: &Other| spawned(o).is_some_and(|kind| kind != husk);
    got.extend(others_nothing_for(&mut ann, 5_000, other).await);
    let kinds: BTreeSet<i32> = got.iter().filter_map(spawned).collect();
    assert_eq!(kinds, BTreeSet::from([husk]));
}

#[tokio::test]
async fn a_listed_mob_of_no_type_keeps_its_share_and_spawns_nothing() {
    hurry();
    // The herd lists the husk alone in the plains, and beside empty types in a desert. The
    // plains show that husks do appear in a world like this.
    for (biome, appear) in [("minecraft:plains", true), ("minecraft:desert", false)] {
        let flat = format!("generator = \"orewyn:flat\"\nbiome = \"{biome}\"");
        let world = WORLD
            .replace("view-distance = 2", "view-distance = 5")
            .replace("generator = \"test:flat\"", &flat)
            .replace("63.0", "-60.0");
        let (instance, mut ann) = herd_in(&world).await;
        instance.command("gamerule advance_time false");
        instance.command("time set midnight");
        let husk = entity_kind("husk");
        let husks = |o: &Other| matches!(o, Other::Spawned { kind, .. } if *kind == husk);
        let got = if appear {
            others_until(&mut ann, |got| got.iter().any(husks)).await
        } else {
            others_nothing_for(&mut ann, 8_000, husks).await
        };
        assert_eq!(got.iter().any(husks), appear, "{biome}");
        drop(ann);
        instance.shutdown().await;
    }
}
