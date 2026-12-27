//! Hits on farm animals: a client hurts a cow, which runs, kills it for what it drops, and
//! finds its health again after a restart. A bee can be killed too.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

mod credit;
mod crowding;
mod name_tags;

use std::path::Path;
use std::time::{Duration, Instant};

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, registry_id, start, world};

/// Longer than the cooldown of a sword and the invulnerability after a hit.
const BETWEEN_SWINGS: Duration = Duration::from_millis(900);

pub(crate) fn config(dir: Option<&Path>) -> String {
    world("survival", 0.5, dir).replace(
        "generator",
        "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
    )
}

/// What is seen from now until `done` holds for it.
pub(crate) async fn next(client: &mut TestClient, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !done(&seen) {
        assert!(Instant::now() < deadline, "{seen:#?}");
        seen.extend(client.others_for(Duration::from_millis(100)).await.unwrap());
    }
    seen
}

pub(crate) fn spawned(seen: &[Other], wanted: &str) -> Vec<i32> {
    let wanted = registry_id("entity_type", wanted);
    let of = |o: &Other| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    };
    seen.iter().filter_map(of).collect()
}

/// Ann in survival with an iron sword, and a cow beside her.
pub(crate) async fn ranch(config: &str) -> (Instance, TestClient, i32) {
    let instance = start(config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    instance.command("summon cow 1.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    (instance, ann, cow)
}

/// Swings at the cow once, where it is now, after her cooldown.
async fn hit(instance: &Instance, ann: &mut TestClient, cow: i32) -> Vec<Other> {
    hit_a("cow", instance, ann, cow).await
}

/// [`hit`] on the only animal of `kind`.
async fn hit_a(kind: &str, instance: &Instance, ann: &mut TestClient, id: i32) -> Vec<Other> {
    let mut seen = ann.others_for(BETWEEN_SWINGS).await.unwrap();
    // It runs, so she goes after it.
    instance.command(&format!("tp Ann @e[type={kind},limit=1]"));
    seen.extend(ann.others_for(Duration::from_millis(200)).await.unwrap());
    ann.attack(id).await.unwrap();
    seen.extend(next(ann, |s| s.contains(&Other::Damaged(id))).await);
    seen
}

/// Goes after the only animal of `kind`, one that a single swing kills, until it is gone: it
/// may walk out of reach before a swing lands.
pub(crate) async fn hunt(
    kind: &str,
    instance: &Instance,
    ann: &mut TestClient,
    id: i32,
) -> Vec<Other> {
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&id));
    let deadline = Instant::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !seen.iter().any(gone) {
        assert!(Instant::now() < deadline, "{seen:#?}");
        seen.extend(ann.others_for(BETWEEN_SWINGS).await.unwrap());
        if !seen.contains(&Other::Signalled(id, 3)) {
            instance.command(&format!("tp Ann @e[type={kind},limit=1]"));
            seen.extend(ann.others_for(Duration::from_millis(100)).await.unwrap());
            ann.attack(id).await.unwrap();
        }
    }
    seen
}

#[tokio::test]
async fn a_hit_cow_runs_and_a_dead_one_drops_what_it_has() {
    let (instance, mut ann, cow) = ranch(&config(None)).await;
    let start_at = {
        let mut seen = hit(&instance, &mut ann, cow).await;
        seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
        seen
    };
    // It runs further than the knockback takes it.
    let far = start_at.iter().any(|o| {
        matches!(o, Other::Moved { id, position, .. } if *id == cow
            && (position.0 - 1.5).hypot(position.2 - 0.5) > 2.0)
    });
    assert!(far, "{start_at:#?}");

    let mut seen = hit(&instance, &mut ann, cow).await;
    seen.extend(
        next(&mut ann, |s| {
            s.iter()
                .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&cow)))
        })
        .await,
    );
    assert!(seen.contains(&Other::Signalled(cow, 3)), "{seen:#?}");
    assert!(!spawned(&seen, "item").is_empty(), "{seen:#?}");
    assert!(!spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_drops_nothing_while_mob_drops_are_off() {
    let (instance, mut ann, cow) = ranch(&config(None)).await;
    instance.command("gamerule mob_drops false");
    hit(&instance, &mut ann, cow).await;
    let mut seen = hit(&instance, &mut ann, cow).await;
    seen.extend(
        next(&mut ann, |s| {
            s.iter()
                .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&cow)))
        })
        .await,
    );
    assert!(spawned(&seen, "item").is_empty(), "{seen:#?}");
    assert!(spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hurt_cow_is_still_hurt_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let (instance, mut ann, cow) = ranch(&config).await;
    hit(&instance, &mut ann, cow).await;
    instance.shutdown().await;

    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // What came with the join is gone, so she leaves and comes back to see the cow.
    instance.command("tp Ann 1000.5 63 0.5");
    ann.others_for(Duration::from_secs(2)).await.unwrap();
    instance.command("tp Ann 0.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    // A cow has 10 health and the sword takes 6, so one more swing is enough.
    let mut seen = hit(&instance, &mut ann, cow).await;
    seen.extend(ann.others_for(Duration::from_secs(1)).await.unwrap());
    assert!(seen.contains(&Other::Signalled(cow, 3)), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dead_goat_leaves_experience_and_no_items() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    instance.command("summon goat 1.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "goat").is_empty()).await;
    let goat = spawned(&seen, "goat")[0];
    // It has 10 health, as a cow has, so two swings of the sword kill it.
    let mut seen = hit_a("goat", &instance, &mut ann, goat).await;
    seen.extend(hit_a("goat", &instance, &mut ann, goat).await);
    seen.extend(ann.others_for(Duration::from_secs(2)).await.unwrap());
    assert!(seen.contains(&Other::Signalled(goat, 3)), "{seen:#?}");
    assert!(!spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    assert!(spawned(&seen, "item").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_dead_chicken_drops_what_it_has() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    instance.command("summon chicken 1.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "chicken").is_empty()).await;
    let chicken = spawned(&seen, "chicken")[0];

    // It has 4 health, so one swing of the sword kills it.
    let seen = hunt("chicken", &instance, &mut ann, chicken).await;
    assert!(seen.contains(&Other::Signalled(chicken, 3)), "{seen:#?}");
    assert!(!spawned(&seen, "item").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bee_dies_of_two_swings_of_a_sword() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    instance.command("summon bee 1.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "bee").is_empty()).await;
    let bee = spawned(&seen, "bee")[0];

    // A bee has 10 health and the sword takes 6. It flies about, so she goes after it.
    let mut seen = Vec::new();
    for _ in 0..2 {
        seen.extend(ann.others_for(BETWEEN_SWINGS).await.unwrap());
        instance.command("tp Ann @e[type=bee,limit=1]");
        seen.extend(ann.others_for(Duration::from_millis(200)).await.unwrap());
        ann.attack(bee).await.unwrap();
        seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(bee))).await);
    }
    seen.extend(
        next(&mut ann, |s| {
            s.iter()
                .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&bee)))
        })
        .await,
    );
    assert!(seen.contains(&Other::Signalled(bee, 3)), "{seen:#?}");
    instance.shutdown().await;
}
