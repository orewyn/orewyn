//! `shoot` and `projectile-hit`.

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::{
    BlockFace, InteractionHand, PlayerActionKind,
};
use orewyn::tools::testclient::{Fought, Other};

use super::{instance_with, player, told};
use crate::common;
use common::building::item;
use common::clock::ticks_pass;
use common::fights::fought_for_ticks;
use common::inventory::Player;
use common::plugins;
use common::worlds::{entity_kind, fought_until, no_others_for, others_until};

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;

/// Ann with `held` in her hand, and Bob `away` blocks to the east.
async fn pair(id: &str, held: &str, away: f64) -> (Instance, Player, Player, plugins::Dir) {
    let (instance, dir) = instance_with(id).await;
    let mut ann = player(&instance, "Ann", 0.5).await;
    let bob = player(&instance, "Bob", 0.5 + away).await;
    scene::stack(&instance, "Ann", held);
    let (name, count) = held.split_once(' ').unwrap_or((held, "1"));
    let count: i32 = count.parse().unwrap();
    ann.until(|a| a.own.total(item(name)) == count).await;
    if held == "bow" {
        scene::give(&instance, "Ann", "arrow", 1);
        ann.until(|a| a.own.total(item("arrow")) == 1).await;
    }
    (instance, ann, bob, dir)
}

/// Draws the bow in full and lets go. The game counts the draw in ticks, so a fixed time
/// draws too briefly on a busy machine.
async fn full_shot(instance: &Instance, ann: &mut Player, pitch: f32) {
    ann.client
        .use_item(InteractionHand::MainHand, (EAST, pitch), 1)
        .await
        .unwrap();
    ann.synced().await;
    ticks_pass(instance, 25).await;
    let release = PlayerActionKind::ReleaseUseItem;
    ann.client
        .dig(release, [0, 0, 0], BlockFace::Down, 0)
        .await
        .unwrap();
}

async fn throw(ann: &mut Player) {
    ann.client
        .use_item(InteractionHand::MainHand, (EAST, 0.0), 1)
        .await
        .unwrap();
}

fn of_kind<'a>(seen: &'a [Other], kind: &str) -> impl Iterator<Item = i32> + 'a {
    let wanted = entity_kind(kind);
    seen.iter().filter_map(move |o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    })
}

/// Whether Bob was knocked back. A knockback lifts; the snowball, whose velocity he is told
/// too, falls.
fn pushed(got: &[Fought]) -> bool {
    got.iter()
        .any(|f| matches!(f, Fought::Velocity { velocity, .. } if velocity.1 > 0.2))
}

#[tokio::test]
async fn a_throw_and_its_hit_are_heard() {
    let (instance, mut ann, mut bob, _dir) = pair("test:entity-acts-see", "snowball 2", 1.5).await;
    throw(&mut ann).await;
    let got = fought_until(&mut bob.client, pushed).await;
    assert!(pushed(&got), "{got:?}");
    told(&mut ann, &["hit entity"]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bow_is_heard_with_its_speed() {
    let (instance, mut ann, _bob, _dir) = pair("test:entity-acts-see", "bow", 6.0).await;
    full_shot(&instance, &mut ann, 80.0).await;
    told(&mut ann, &["shoot arrow 3000", "hit block"]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_shot_keeps_the_arrow() {
    let (instance, mut ann, mut bob, _dir) = pair("test:entity-acts-stop", "bow", 6.0).await;
    full_shot(&instance, &mut ann, -2.0).await;
    ann.synced().await;
    let shot = |o: &Other| of_kind(std::slice::from_ref(o), "arrow").next().is_some();
    no_others_for(&mut bob.client, 1000, shot).await;
    // The inventory is shown again when it changes.
    scene::give(&instance, "Ann", "stone", 1);
    ann.until(|a| a.own.total(item("stone")) == 1).await;
    assert_eq!(ann.own.total(item("arrow")), 1, "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_slows_a_shot() {
    let (instance, mut ann, mut bob, _dir) = pair("test:entity-acts-change", "bow", 6.0).await;
    full_shot(&instance, &mut ann, -2.0).await;
    let shot = |got: &[Other]| of_kind(got, "arrow").next();
    let mut got = others_until(&mut bob.client, |got| shot(got).is_some()).await;
    let arrow = shot(&got).unwrap();
    // Two seconds of flight, in ticks: a busy machine takes longer for them.
    let stats = instance.kernel_stats();
    let end = stats.ticks() + 40;
    got.extend(others_until(&mut bob.client, |_| stats.ticks() >= end).await);
    let far = got.iter().any(
        |o| matches!(o, Other::Moved { id, position, .. } if *id == arrow && position.0 > 3.0),
    );
    assert!(!far, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_hit_passes_a_player_by() {
    let (instance, mut ann, mut bob, _dir) = pair("test:entity-acts-keep", "snowball 2", 1.5).await;
    throw(&mut ann).await;
    ann.synced().await;
    // Longer than the snowball takes to reach him.
    let got = fought_for_ticks(&instance, &mut bob.client, 20).await;
    assert!(!pushed(&got), "{got:?}");
    instance.shutdown().await;
}
