//! What wind charged, weaving, oozing and infested do around a mob or a player (ADR-2861), and
//! the fire that a mob keeps over a restart.

use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::{joined, state};
use crate::common::clock::InGame;
use crate::common::worlds::others_until;
use crate::mobs_hurt::{config, next, spawned};

/// Ann beside a cow that stands still and has `effect`.
async fn beside(effect: &str) -> (Instance, TestClient, i32) {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::summon(&instance, "cow", [1.5, 63.0, 0.5], "{NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    scene::effect(&instance, "@e[type=cow]", effect, 600, 0);
    (instance, ann, cow)
}

/// Kills the cow with one swing and reads until `done` holds.
async fn kill(
    instance: &Instance,
    ann: &mut TestClient,
    cow: i32,
    done: impl Fn(&[Other]) -> bool,
) -> Vec<Other> {
    scene::effect(instance, "Ann", "strength", 600, 20);
    scene::stack(instance, "Ann", "iron_sword");
    ann.others_in(Duration::from_millis(1500)).await.unwrap();
    ann.attack(cow).await.unwrap();
    others_until(ann, done).await
}

/// The cobwebs on the floor around the block at `[x, 63, 0]`.
fn webs(client: &TestClient, x: i32) -> usize {
    let web = state("cobweb");
    (x - 1..=x + 1)
        .flat_map(|x| (-1..=1).map(move |z| (x, z)))
        .filter(|&(x, z)| client.block_at(x, 63, z) == web)
        .count()
}

/// Reads until there are two cobwebs around `[x, 63, 0]`, and says how many there are.
async fn woven(client: &mut TestClient, x: i32) -> usize {
    for _ in 0..100 {
        if webs(client, x) >= 2 {
            break;
        }
        client.others_in(Duration::from_millis(100)).await.unwrap();
    }
    webs(client, x)
}

#[tokio::test]
async fn a_wind_charged_mob_bursts_when_its_body_goes() {
    let (instance, mut ann, cow) = beside("wind_charged").await;
    let pushed = |s: &[Other]| s.iter().any(|o| matches!(o, Other::Pushed(_)));
    let seen = kill(&instance, &mut ann, cow, pushed).await;
    assert!(seen.contains(&Other::Signalled(cow, 3)), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_weaving_mob_leaves_cobwebs() {
    let (instance, mut ann, cow) = beside("weaving").await;
    let gone = move |s: &[Other]| s.contains(&Other::Removed(vec![cow]));
    kill(&instance, &mut ann, cow, gone).await;
    let webs = woven(&mut ann, 1).await;
    assert!((2..=3).contains(&webs), "{webs}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_oozing_mob_leaves_two_slimes() {
    let (instance, mut ann, cow) = beside("oozing").await;
    let two = |s: &[Other]| spawned(s, "slime").len() >= 2;
    let seen = kill(&instance, &mut ann, cow, two).await;
    assert_eq!(spawned(&seen, "slime").len(), 2, "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn hits_on_infested_mobs_let_silverfish_out() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for x in 0..8 {
        for z in 0..8 {
            let (x, z) = (2 * x - 8, 2 * z - 8);
            let at = [f64::from(x), 63.0, f64::from(z)];
            scene::summon(&instance, "cow", at, "{NoAI:1b}");
        }
    }
    next(&mut ann, |s| spawned(s, "cow").len() >= 64).await;
    scene::effect(&instance, "@e[type=cow]", "infested", 600, 0);
    scene::effect(&instance, "@e[type=cow]", "instant_damage", 30, 0);
    let seen = next(&mut ann, |s| !spawned(s, "silverfish").is_empty()).await;
    assert!(!spawned(&seen, "silverfish").is_empty());
    instance.shutdown().await;
}

#[tokio::test]
async fn a_weaving_player_who_dies_leaves_cobwebs() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::effect(&instance, "Ann", "weaving", 600, 0);
    scene::effect(&instance, "Ann", "instant_damage", 1, 5);
    let webs = woven(&mut ann, 0).await;
    assert!((2..=3).contains(&webs), "{webs}");
    instance.shutdown().await;
}

/// Whether the entity data of `id` shows flames.
fn burns(seen: &[Other], id: i32) -> bool {
    let of = |o: &Other| match o {
        Other::Described { id: of, values } if *of == id => values.iter().any(|(i, v)| {
            *i == 0 && matches!(v, EntityDataValue::Byte { value } if value & 1 != 0)
        }),
        _ => false,
    };
    seen.iter().any(of)
}

#[tokio::test]
async fn a_burning_mob_still_burns_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::summon(&instance, "cow", [2.5, 63.0, 0.5], "{NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    scene::block(&instance, [2, 63, 0], "fire");
    next(&mut ann, |s| burns(s, cow)).await;
    scene::block(&instance, [2, 63, 0], "air");
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut bob = joined(&instance, "Bob").await;
    // There is no fire left to stand in, so what hurts it is what it was saved with.
    next(&mut bob, |s| {
        s.iter().any(|o| matches!(o, Other::Damaged(_)))
    })
    .await;
    instance.shutdown().await;
}
