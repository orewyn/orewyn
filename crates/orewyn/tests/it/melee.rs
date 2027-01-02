//! A player hits another: health, knockback and what both clients are shown, and the
//! `orewyn:player/attack` and `orewyn:player/damage` events (issue #196).

use crate::common::building::handled;
use crate::common::clock::InGame;
use crate::common::fights::{fought_for_ticks, no_fight_for};
use crate::common::scene;
use crate::common::scene_fight;
use crate::common::worlds::fought_until;
use crate::death::spawned as first_spawned;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use crate::mobs_hurt::{next, spawned};
use common::clients::only;
use common::worlds::{join, others_until};

mod around;
mod attributes;
mod gear;
mod hits;
mod poses;
mod range;
mod use_range;

pub(crate) const SURVIVAL: &str = "keep-alive-interval-ms = 100\nkeep-alive-timeout-ms = 4000\n\
    [worlds]\ndefault = \"orewyn:lobby\"\nview-distance = 4\n\
    [worlds.\"orewyn:lobby\"]\nspawn = [0.5, 64.0, 0.5]\ngame-mode = \"survival\"\n\
    [worlds.\"orewyn:arena\"]\nspawn = [0.5, 64.0, 0.5]\n";

/// Summons a cow whose middle is at x = 5.5, 4.6 from the eyes of who joined at x = 0.5, and
/// returns its ID. `NoAI` holds it there.
async fn still_cow(instance: &Instance, client: &mut TestClient) -> i32 {
    scene::summon(instance, "cow", [5.5, 63.0, 0.5], "{NoAI:1b}");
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
    let instance = common::plugins::start(&scene::add(only(on).clone()), SURVIVAL).await;
    duel_on(instance, 64.0).await
}

/// The same on a running instance whose floor is at `y`.
pub async fn duel_on(instance: Instance, y: f64) -> Duel {
    let (mut ann, ann_joined) = join(&instance, "Ann").await;
    let (mut bob, bob_joined) = join(&instance, "Bob").await;
    ann.move_to(0.5, y, 0.5).await.unwrap();
    bob.move_to(2.0, y, 0.5).await.unwrap();
    // Both read what they are told on joining, and the cooldown of a first swing passes.
    let stats = instance.kernel_stats();
    let rested = stats.ticks() + 22;
    let got = others_until(&mut ann, |got| {
        stats.ticks() >= rested && first_spawned(got).is_some_and(|id| is_at(got, id, 2.0))
    })
    .await;
    let bob_seen = first_spawned(&got).unwrap_or_else(|| panic!("Ann does not see Bob: {got:?}"));
    others_until(&mut bob, |got| {
        stats.ticks() >= rested && first_spawned(got).is_some()
    })
    .await;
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
    client.fought_in(Duration::from_millis(600)).await.unwrap()
}

/// What `client` is told of a fight, until its health is part of it.
pub async fn hurt(client: &mut TestClient) -> Vec<Fought> {
    fought_until(client, |got| !health(got).is_empty()).await
}

/// Lets `ticks` ticks of the game pass, as the cooldown of an attack takes, while both read
/// what they are told.
pub async fn rest(d: &mut Duel, ticks: u64) {
    // Both at once: a player who reads nothing for 4 s is timed out.
    tokio::join!(
        fought_for_ticks(&d.instance, &mut d.ann, ticks),
        fought_for_ticks(&d.instance, &mut d.bob, ticks)
    );
}

/// Whether `got` says last that the entity `id` is at `x`.
fn is_at(got: &[Other], id: i32, x: f64) -> bool {
    let last = got.iter().rev().find_map(|o| match o {
        Other::Spawned {
            id: of, position, ..
        }
        | Other::Moved {
            id: of, position, ..
        } if *of == id => Some(position.0),
        _ => None,
    });
    last.is_some_and(|at| (at - x).abs() < 0.01)
}

fn is_health(f: &Fought) -> bool {
    matches!(f, Fought::Health(_))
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
    let bob = d.bob_id;
    let knocks = |f: &Fought| matches!(f, Fought::Velocity { id, .. } if *id == bob);
    let hurts = |f: &Fought| matches!(f, Fought::Damaged { id, .. } if *id == bob);
    let got = fought_until(&mut d.bob, |got| {
        !health(got).is_empty()
            && got
                .iter()
                .any(|f| matches!(f, Fought::Flinched(id, _) if *id == bob))
            && got.iter().any(knocks)
            && got.iter().any(hurts)
    })
    .await;
    no_fight_for(&mut d.bob, 600, is_health).await;
    assert_eq!(health(&got), [19.0], "{got:?}");
    let ann = got.iter().find_map(|f| match f {
        Fought::Damaged { id, cause, .. } if *id == d.bob_id => *cause,
        _ => None,
    });
    assert!(ann.is_some_and(|id| id != d.bob_id), "{got:?} {}", d.ann_id);
    assert!(
        got.iter()
            .any(|f| matches!(f, Fought::Flinched(id, _) if *id == d.bob_id)),
        "{got:?}"
    );
    let pushed = got.iter().find_map(|f| match f {
        Fought::Velocity { id, velocity } if *id == d.bob_id => Some(*velocity),
        _ => None,
    });
    // Away from Ann, who is towards negative x, and up.
    let (x, y, _) = pushed.unwrap_or_else(|| panic!("no knockback: {got:?}"));
    assert!(x > 0.3 && y > 0.3, "{pushed:?}");
    let seen_as = d.bob_seen;
    let flashes = |f: &Fought| matches!(f, Fought::Damaged { id, .. } if *id == seen_as);
    let shown = fought_until(&mut d.ann, |got| got.iter().any(flashes)).await;
    assert!(shown.iter().any(flashes), "{shown:?}");
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_player_out_of_reach_is_not_hit() {
    let mut d = duel("").await;
    d.bob.move_to(9.0, 64.0, 0.5).await.unwrap();
    let bob = d.bob_seen;
    others_until(&mut d.ann, |got| is_at(got, bob, 9.0)).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    handled(&mut d.ann).await;
    no_fight_for(&mut d.bob, 600, is_health).await;
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_an_attack() {
    let mut d = duel("test:pacifist").await;
    d.ann.attack(d.bob_seen).await.unwrap();
    handled(&mut d.ann).await;
    no_fight_for(&mut d.bob, 600, |_| true).await;
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_changes_the_damage_stage() {
    let mut d = duel("test:sturdy").await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let got = hurt(&mut d.bob).await;
    no_fight_for(&mut d.bob, 600, is_health).await;
    // Five times the bare hand's 1.
    assert_eq!(health(&got), [15.0]);
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_cancels_the_damage() {
    let dir = only("test:sturdy");
    // Its own file: by default every test would share one.
    let ops = dir.path.join("ops.json");
    let config = format!("ops-file = {ops:?}\n{SURVIVAL}");
    let mut d = duel_on(
        common::plugins::start(&scene::add(dir.clone()), &config).await,
        64.0,
    )
    .await;
    // The operator level reaches Bob's client before the hit.
    scene_fight::operator(&d.instance, "Bob", true);
    scene_fight::done(&d.instance, &mut d.bob).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    handled(&mut d.ann).await;
    // No health, hurt animation or knockback.
    no_fight_for(&mut d.bob, 600, |_| true).await;
    d.instance.shutdown().await;
}
