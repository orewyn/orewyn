//! A player hits another: health, knockback and what both clients are shown, and the
//! `orewyn:player/attack` and `orewyn:player/damage` events (issue #196).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::clients::only;
use common::worlds::join;

mod gear;
mod hits;
mod range;
mod use_range;

pub(crate) const SURVIVAL: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 4\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"survival\"\n\
    [worlds.\"orewyn:arena\"]\nspawn = [0.5, 64.0, 0.5]\n";

/// Summons a cow whose middle is at x = 5.5, 4.6 from the eyes of who joined at x = 0.5, and
/// returns its ID. Stone two high around it holds it there: `NoAI` does not hold a mob yet,
/// and a few steps would take it out of reach.
async fn penned_cow(instance: &Instance, client: &mut TestClient) -> i32 {
    instance.command("fill 4 63 -1 6 64 1 stone");
    instance.command("fill 5 63 0 5 64 0 air");
    instance.command("summon cow 5.5 63 0.5 {NoAI:1b}");
    let got = next(client, |s| !spawned(s, "cow").is_empty()).await;
    spawned(&got, "cow")[0]
}

pub struct Duel {
    pub instance: Instance,
    pub ann: TestClient,
    ann_id: i32,
    pub bob: TestClient,
    bob_id: i32,
    /// Bob as Ann's client numbers it.
    pub bob_seen: i32,
}

/// Ann and Bob a step apart, each standing on the ground and seeing the other.
pub async fn duel(on: &str) -> Duel {
    let instance = common::plugins::start(&only(on), SURVIVAL).await;
    duel_on(instance, 64.0).await
}

/// The same on a running instance whose floor is at `y`.
pub async fn duel_on(instance: Instance, y: f64) -> Duel {
    // Healing would hide what a hit takes; `hunger` covers it.
    instance.command("gamerule natural_health_regeneration false");
    let (mut ann, ann_joined) = join(&instance, "Ann").await;
    let (mut bob, bob_joined) = join(&instance, "Bob").await;
    ann.move_to(0.5, y, 0.5).await.unwrap();
    bob.move_to(2.0, y, 0.5).await.unwrap();
    let got = ann.others_for(Duration::from_millis(800)).await.unwrap();
    let bob_seen = got
        .iter()
        .find_map(|o| match o {
            Other::Spawned { id, .. } => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("Ann does not see Bob: {got:?}"));
    bob.others_for(Duration::from_millis(300)).await.unwrap();
    Duel {
        instance,
        ann,
        ann_id: ann_joined.entity_id,
        bob,
        bob_id: bob_joined.entity_id,
        bob_seen,
    }
}

pub async fn fought(client: &mut TestClient) -> Vec<Fought> {
    client.fought_for(Duration::from_millis(600)).await.unwrap()
}

pub fn health(got: &[Fought]) -> Vec<f32> {
    got.iter()
        .filter_map(|f| match f {
            Fought::Health(h) => Some(*h),
            _ => None,
        })
        .collect()
}

#[tokio::test]
async fn a_hit_hurts_knocks_back_and_is_shown_to_both() {
    let mut d = duel("").await;
    // Twice at once: the second swing finds Bob invulnerable.
    d.ann.attack(d.bob_seen).await.unwrap();
    d.ann.attack(d.bob_seen).await.unwrap();
    let got = fought(&mut d.bob).await;
    assert_eq!(health(&got), [19.0], "{got:?}");
    let ann = got.iter().find_map(|f| match f {
        Fought::Damaged { id, cause, .. } if *id == d.bob_id => *cause,
        _ => None,
    });
    assert!(ann.is_some_and(|id| id != d.bob_id), "{got:?} {}", d.ann_id);
    assert!(got.contains(&Fought::Flinched(d.bob_id)), "{got:?}");
    let pushed = got.iter().find_map(|f| match f {
        Fought::Velocity { id, velocity } if *id == d.bob_id => Some(*velocity),
        _ => None,
    });
    // Away from Ann, who is towards negative x, and up.
    let (x, y, _) = pushed.unwrap_or_else(|| panic!("no knockback: {got:?}"));
    assert!(x > 0.3 && y > 0.3, "{pushed:?}");
    let shown = fought(&mut d.ann).await;
    assert!(
        shown
            .iter()
            .any(|f| matches!(f, Fought::Damaged { id, .. } if *id == d.bob_seen)),
        "{shown:?}"
    );
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_player_out_of_reach_is_not_hit() {
    let mut d = duel("").await;
    d.bob.move_to(9.0, 64.0, 0.5).await.unwrap();
    d.ann.others_for(Duration::from_millis(300)).await.unwrap();
    d.ann.attack(d.bob_seen).await.unwrap();
    assert!(health(&fought(&mut d.bob).await).is_empty());
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_an_attack() {
    let mut d = duel("test:pacifist").await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let got = fought(&mut d.bob).await;
    assert_eq!(got, []);
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_changes_the_damage_stage() {
    let mut d = duel("test:sturdy").await;
    d.ann.attack(d.bob_seen).await.unwrap();
    // Five times the bare hand's 1.
    assert_eq!(health(&fought(&mut d.bob).await), [15.0]);
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_the_damage() {
    let dir = only("test:sturdy");
    // Its own file: by default every test would share one.
    let ops = dir.path.join("ops.json");
    let config = format!("ops-file = {ops:?}\n{SURVIVAL}");
    let mut d = duel_on(common::plugins::start(&dir, &config).await, 64.0).await;
    d.instance.command("op Bob");
    // The operator level reaches Bob's client before the hit.
    d.bob.others_for(Duration::from_millis(300)).await.unwrap();
    d.ann.attack(d.bob_seen).await.unwrap();
    // No health, hurt animation or knockback.
    assert_eq!(fought(&mut d.bob).await, []);
    d.instance.shutdown().await;
}
