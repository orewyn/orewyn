//! What a sweeping swing and the smash of a mace reach beside their target (issue #3151).

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::auth::offline_uuid;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::building::joined;
use crate::common::fights::fought_for_ticks;
use crate::common::worlds::others_until;
use crate::melee_weapons::leave_floor;
use crate::mobs_hurt::{config, next, spawned};

use super::{duel_on, rest};

/// Summons one more of `what` and returns its ID.
async fn summoned(
    instance: &Instance,
    client: &mut TestClient,
    what: &str,
    at: [f64; 3],
    nbt: &str,
) -> i32 {
    scene::summon(instance, what, at, nbt);
    let got = next(client, |s| !spawned(s, what).is_empty()).await;
    spawned(&got, what)[0]
}

/// `{Owner:..}` for a pet of `name`.
fn owned_by(name: &str) -> String {
    let id = offline_uuid(name).into_bytes();
    let parts = id.as_chunks::<4>().0.iter();
    let parts: Vec<String> = parts
        .map(|&part| i32::from_be_bytes(part).to_string())
        .collect();
    format!("{{Owner:[I;{}]}}", parts.join(","))
}

#[tokio::test]
async fn a_sweep_hurts_the_mobs_beside_the_target_but_no_pet_of_the_attacker() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::stack(&instance, "Ann", "iron_sword");
    let cow = summoned(&instance, &mut ann, "cow", [1.5, 63.0, 0.5], "{NoAI:1b}").await;
    let pet = summoned(
        &instance,
        &mut ann,
        "wolf",
        [1.5, 63.0, -0.5],
        &owned_by("Ann"),
    )
    .await;
    let pig = summoned(&instance, &mut ann, "pig", [1.5, 63.0, 1.5], "{NoAI:1b}").await;
    // She stands on the ground, and the sword is ready.
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    fought_for_ticks(&instance, &mut ann, 30).await;
    ann.attack(cow).await.unwrap();
    let seen = next(&mut ann, |s| s.contains(&Other::Damaged(pig))).await;
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    assert!(!seen.contains(&Other::Damaged(pet)), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sweep_at_a_player_hurts_the_mob_beside_them() {
    let instance = scene::start(&config(None), "stone").await;
    let mut d = duel_on(instance, 63.0).await;
    scene::stack(&d.instance, "Ann", "iron_sword");
    let at = [2.0, 63.0, 1.5];
    let pig = summoned(&d.instance, &mut d.ann, "pig", at, "{NoAI:1b}").await;
    rest(&mut d, 30).await;
    d.ann.attack(d.bob_seen).await.unwrap();
    let hurt = |s: &[Other]| s.contains(&Other::Damaged(pig));
    let seen = others_until(&mut d.ann, hurt).await;
    assert!(hurt(&seen), "{seen:#?}");
    d.instance.shutdown().await;
}

#[tokio::test]
async fn a_smash_throws_the_mobs_around_its_target() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let cow = summoned(&instance, &mut ann, "cow", [1.5, 63.0, 0.5], "{NoAI:1b}").await;
    scene::stack(&instance, "Ann", "mace");
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    // A mace is ready again after 34 ticks.
    fought_for_ticks(&instance, &mut ann, 40).await;
    // Out of the reach of a sweep, within that of a smash. It comes last, as it walks.
    let pig = summoned(&instance, &mut ann, "pig", [3.5, 63.0, 0.5], "").await;
    leave_floor(&mut ann, 66.0).await;
    fought_for_ticks(&instance, &mut ann, 2).await;
    leave_floor(&mut ann, 63.0).await;
    ann.attack(cow).await.unwrap();
    let thrown = |s: &[Other]| {
        s.iter().any(
            |o| matches!(o, Other::Moved { id, position, .. } if *id == pig && position.1 > 63.3),
        )
    };
    let seen = others_until(&mut ann, thrown).await;
    assert!(thrown(&seen), "{seen:#?}");
    instance.shutdown().await;
}
