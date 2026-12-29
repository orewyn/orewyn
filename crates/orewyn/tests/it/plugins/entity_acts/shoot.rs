//! `shoot` and `projectile-hit`.

use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other};

use super::{instance_with, player, told};
use crate::bows::shoot;
use crate::common;
use common::building::item;
use common::inventory::Player;
use common::plugins;
use common::worlds::entity_kind;

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;

/// Ann with `held` in her hand, and Bob `away` blocks to the east.
async fn pair(id: &str, held: &str, away: f64) -> (Instance, Player, Player, plugins::Dir) {
    let (instance, dir) = instance_with(id).await;
    let mut ann = player(&instance, "Ann", 0.5).await;
    let bob = player(&instance, "Bob", 0.5 + away).await;
    instance.command(&format!("give Ann {held}"));
    if held == "bow" {
        instance.command("give Ann arrow 1");
    }
    ann.wait(600).await;
    (instance, ann, bob, dir)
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

/// Whether Bob was knocked back within a second. A knockback lifts; the snowball, whose
/// velocity he is told too, falls.
async fn pushed(bob: &mut Player) -> bool {
    let got = bob.client.fought_in(Duration::from_secs(1)).await.unwrap();
    got.iter()
        .any(|f| matches!(f, Fought::Velocity { velocity, .. } if velocity.1 > 0.2))
}

#[tokio::test]
async fn a_throw_and_its_hit_are_heard() {
    hurry();
    let (instance, mut ann, mut bob, _dir) = pair("test:entity-acts-see", "snowball 2", 1.5).await;
    throw(&mut ann).await;
    assert!(pushed(&mut bob).await);
    told(&mut ann, &["hit entity"]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bow_is_heard_with_its_speed() {
    hurry();
    let (instance, mut ann, _bob, _dir) = pair("test:entity-acts-see", "bow", 6.0).await;
    shoot(&mut ann.client, (EAST, 80.0), 1300).await;
    told(&mut ann, &["shoot arrow 3000", "hit block"]).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_shot_keeps_the_arrow() {
    hurry();
    let (instance, mut ann, mut bob, _dir) = pair("test:entity-acts-stop", "bow", 6.0).await;
    shoot(&mut ann.client, (EAST, -2.0), 1300).await;
    let got = bob.client.others_in(Duration::from_secs(1)).await.unwrap();
    assert_eq!(of_kind(&got, "arrow").count(), 0, "{got:?}");
    // The inventory is shown again when it changes.
    instance.command("give Ann stone");
    ann.until(|a| a.own.total(item("stone")) == 1).await;
    assert_eq!(ann.own.total(item("arrow")), 1, "{:?}", ann.own);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_slows_a_shot() {
    hurry();
    let (instance, mut ann, mut bob, _dir) = pair("test:entity-acts-change", "bow", 6.0).await;
    shoot(&mut ann.client, (EAST, -2.0), 1300).await;
    let got = bob.client.others_in(Duration::from_secs(2)).await.unwrap();
    let arrow = of_kind(&got, "arrow").next().unwrap();
    let far = got.iter().any(
        |o| matches!(o, Other::Moved { id, position, .. } if *id == arrow && position.0 > 3.0),
    );
    assert!(!far, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_stopped_hit_passes_a_player_by() {
    hurry();
    let (instance, mut ann, mut bob, _dir) = pair("test:entity-acts-keep", "snowball 2", 1.5).await;
    throw(&mut ann).await;
    assert!(!pushed(&mut bob).await);
    instance.shutdown().await;
}
