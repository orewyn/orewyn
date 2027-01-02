//! Hits on farm animals: a client hurts a cow, which runs, kills it for what it drops, and
//! finds its health again after a restart. A bee can be killed too.

mod credit;
mod crowding;
mod name_tags;

use crate::common::clock;
use crate::common::clock::{InGame, hurry};
use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::common::scene;
use common::building::{joined, registry_id, rejoined, start, with_mobs, world};
use common::mobs::removed;
use common::worlds::no_others_for;

/// Longer than the cooldown of a sword and the invulnerability after a hit.
const BETWEEN_SWINGS: Duration = Duration::from_millis(900);

pub(crate) fn config(dir: Option<&Path>) -> String {
    with_mobs(&world("survival", 0.5, dir))
}

/// Reads into `seen` until `done` holds for all of it, or for 30 seconds.
pub(crate) async fn until(
    client: &mut TestClient,
    seen: &mut Vec<Other>,
    done: impl Fn(&[Other]) -> bool,
) {
    let deadline = clock::now() + Duration::from_secs(30);
    while !done(seen) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(client.others_in(Duration::from_millis(100)).await.unwrap());
    }
}

/// What is seen from now until `done` holds for it.
pub(crate) async fn next(client: &mut TestClient, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let mut seen = Vec::new();
    until(client, &mut seen, done).await;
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
    ranched(start(config, "stone").await).await
}

/// [`ranch`] with the scene plugin, which no config line can add beside that of `test:stock`.
pub(crate) async fn scene_ranch(config: &str) -> (Instance, TestClient, i32) {
    ranched(scene::start(config, "stone").await).await
}

async fn ranched(instance: Instance) -> (Instance, TestClient, i32) {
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
    let mut seen = ann.others_in(BETWEEN_SWINGS).await.unwrap();
    // It runs, so she goes after it.
    instance.command(&format!("tp Ann @e[type={kind},limit=1]"));
    seen.extend(ann.others_in(Duration::from_millis(200)).await.unwrap());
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
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !removed(&seen, id) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.others_in(BETWEEN_SWINGS).await.unwrap());
        if !seen.contains(&Other::Signalled(id, 3)) {
            instance.command(&format!("tp Ann @e[type={kind},limit=1]"));
            seen.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
            ann.attack(id).await.unwrap();
        }
    }
    seen
}

#[tokio::test]
async fn a_hit_cow_runs_and_a_dead_one_drops_what_it_has() {
    hurry();
    let (instance, mut ann, cow) = ranch(&config(None)).await;
    // It runs further than the knockback takes it.
    let far = |seen: &[Other]| {
        seen.iter().any(|o| {
            matches!(o, Other::Moved { id, position, .. } if *id == cow
                && (position.0 - 1.5).hypot(position.2 - 0.5) > 2.0)
        })
    };
    let mut fled = hit(&instance, &mut ann, cow).await;
    until(&mut ann, &mut fled, far).await;
    assert!(far(&fled), "{fled:#?}");

    let mut seen = hit(&instance, &mut ann, cow).await;
    seen.extend(next(&mut ann, |s| removed(s, cow)).await);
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
    seen.extend(next(&mut ann, |s| removed(s, cow)).await);
    assert!(spawned(&seen, "item").is_empty(), "{seen:#?}");
    assert!(spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hurt_cow_is_still_hurt_after_a_restart() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let (instance, mut ann, cow) = ranch(&config).await;
    hit(&instance, &mut ann, cow).await;
    instance.shutdown().await;

    let (instance, mut ann) = rejoined(&config).await;
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    // A cow has 10 health and the sword takes 6, so one more swing is enough.
    let mut seen = hit(&instance, &mut ann, cow).await;
    let dies = Other::Signalled(cow, 3);
    until(&mut ann, &mut seen, |s| s.contains(&dies)).await;
    assert!(seen.contains(&dies), "{seen:#?}");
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
    let gone = |s: &[Other]| removed(s, goat) && !spawned(s, "experience_orb").is_empty();
    until(&mut ann, &mut seen, gone).await;
    assert!(seen.contains(&Other::Signalled(goat, 3)), "{seen:#?}");
    assert!(!spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    assert!(spawned(&seen, "item").is_empty(), "{seen:#?}");
    let item = registry_id("entity_type", "item");
    let dropped = |o: &Other| matches!(o, Other::Spawned { kind, .. } if *kind == item);
    no_others_for(&mut ann, 2_000, dropped).await;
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
        seen.extend(ann.others_in(BETWEEN_SWINGS).await.unwrap());
        instance.command("tp Ann @e[type=bee,limit=1]");
        seen.extend(ann.others_in(Duration::from_millis(200)).await.unwrap());
        ann.attack(bee).await.unwrap();
        seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(bee))).await);
    }
    seen.extend(next(&mut ann, |s| removed(s, bee)).await);
    assert!(seen.contains(&Other::Signalled(bee, 3)), "{seen:#?}");
    instance.shutdown().await;
}
