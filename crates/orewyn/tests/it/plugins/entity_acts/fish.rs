//! `fish`: the cast and the reel.

use crate::common::clock::hurry;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use super::{instance_with, told};
use crate::common;
use crate::fishing::{pool_on, use_rod};
use common::building::item;
use common::inventory::Player;
use common::mobs::removed;
use common::plugins;
use common::worlds::{entity_kind, no_others_for, others_until};

/// Looks east and a little down, into the pool.
const EAST: (f32, f32) = (-90.0, 20.0);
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

/// Casts and waits until Bob sees the bobber.
async fn cast(ann: &mut Player, bob: &mut TestClient) -> i32 {
    use_rod(ann, EAST, 1).await;
    let seen = others_until(bob, |o| bobber(o).is_some()).await;
    bobber(&seen).unwrap()
}

#[tokio::test]
async fn a_line_is_heard_as_it_is_cast_and_reeled_in() {
    hurry();
    let (instance, mut ann, _bob, _dir) = pool("test:entity-acts-see").await;
    use_rod(&mut ann, EAST, 1).await;
    told(&mut ann, &["fish cast 0"]).await;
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
async fn a_stopped_reel_leaves_the_bobber_in_the_water() {
    hurry();
    let (instance, mut ann, mut bob, _dir) = pool("test:entity-acts-slack").await;
    let id = cast(&mut ann, &mut bob).await;
    use_rod(&mut ann, EAST, 2).await;
    ann.synced().await;
    let gone = |o: &Other| removed(std::slice::from_ref(o), id);
    no_others_for(&mut bob, 1000, gone).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_changes_the_catch_and_its_experience() {
    hurry();
    let (instance, mut ann, mut bob, _dir) = pool("test:entity-acts-change").await;
    cast(&mut ann, &mut bob).await;
    use_rod(&mut ann, EAST, 2).await;
    ann.until(|a| a.own.total(item("diamond")) == 1 && a.experience.is_some_and(|(_, t)| t == 7))
        .await;
    instance.shutdown().await;
}
