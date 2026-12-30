//! `fish`: the cast, the bite, the miss and the reel.

use crate::common::clock::hurry;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use super::{instance_with, told};
use crate::common;
use crate::fishing::{pool_on, use_rod};
use common::building::item;
use common::inventory::Player;
use common::mobs::removed;
use common::plugins;
use common::worlds::{entity_kind, no_others_for, nothing_for, others_until, until};

/// Looks east and a little down, into the pool.
const EAST: (f32, f32) = (-90.0, 20.0);
const SPLASH: &str = "minecraft:entity.fishing_bobber.splash";

/// The pool with only the plugin `id`.
async fn pool(id: &str) -> (Instance, Player, TestClient, plugins::Dir) {
    let (instance, dir) = instance_with(id).await;
    let (instance, ann, bob) = Box::pin(pool_on(instance)).await;
    (instance, ann, bob, dir)
}

fn bobber(seen: &[Other]) -> Option<i32> {
    let wanted = entity_kind("fishing_bobber");
    seen.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    })
}

fn splashed(seen: &[Seen]) -> bool {
    seen.iter()
        .any(|s| matches!(s, Seen::PlayedSound { name, .. } if name == SPLASH))
}

#[tokio::test]
async fn a_line_is_heard_as_it_is_cast_bitten_missed_and_reeled_in() {
    hurry();
    let (instance, mut ann, _bob, _dir) = pool("test:entity-acts-see").await;
    use_rod(&mut ann, EAST, 1).await;
    told(&mut ann, &["fish cast 0"]).await;
    told(&mut ann, &["fish bite 0"]).await;
    told(&mut ann, &["fish miss 0"]).await;
    use_rod(&mut ann, EAST, 2).await;
    told(&mut ann, &["fish reel 0"]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_cast_shows_no_bobber() {
    let (instance, mut ann, mut bob, _dir) = pool("test:entity-acts-stop").await;
    use_rod(&mut ann, EAST, 1).await;
    ann.synced().await;
    let cast = |o: &Other| bobber(std::slice::from_ref(o)).is_some();
    no_others_for(&mut bob, 1000, cast).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_bite_and_reel_leave_the_bobber_in_the_water() {
    hurry();
    let (instance, mut ann, mut bob, _dir) = pool("test:entity-acts-slack").await;
    use_rod(&mut ann, EAST, 1).await;
    let cast = others_until(&mut bob, |o| bobber(o).is_some()).await;
    let id = bobber(&cast).unwrap();
    // With this lure a fish would have bitten by now.
    let splash = |s: &Seen| splashed(std::slice::from_ref(s));
    nothing_for(&mut ann.client, 30_000, splash).await;
    use_rod(&mut ann, EAST, 2).await;
    ann.synced().await;
    let gone = |o: &Other| removed(std::slice::from_ref(o), id);
    no_others_for(&mut bob, 1000, gone).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_changes_the_catch_and_its_experience() {
    hurry();
    let (instance, mut ann, _bob, _dir) = pool("test:entity-acts-change").await;
    use_rod(&mut ann, EAST, 1).await;
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let bite = until(&mut ann.client, read, splashed).await;
    assert!(splashed(&bite), "{bite:?}");
    use_rod(&mut ann, EAST, 2).await;
    ann.until(|a| a.own.total(item("diamond")) == 1 && a.experience.is_some_and(|(_, t)| t == 7))
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_watched_reel_still_brings_experience() {
    hurry();
    let (instance, mut ann, _bob, _dir) = pool("test:entity-acts-see").await;
    use_rod(&mut ann, EAST, 1).await;
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    let bite = until(&mut ann.client, read, splashed).await;
    assert!(splashed(&bite), "{bite:?}");
    use_rod(&mut ann, EAST, 2).await;
    ann.until(|a| a.experience.is_some_and(|(_, t)| t > 0))
        .await;
    instance.shutdown().await;
}
