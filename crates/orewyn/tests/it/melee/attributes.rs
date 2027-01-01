//! A hit does the damage of the attributes that a plugin set (ADR-2709).

use crate::common::answers::seen_until;
use crate::common::fights::fought_for_ticks;
use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use super::{Duel, SURVIVAL, duel_on, hurt};
use crate::common::plugins;

/// The health that `client` is told of last.
async fn health(client: &mut TestClient) -> f32 {
    let got = hurt(client).await;
    let told = got.iter().rev().find_map(|f| match f {
        Fought::Health(health) => Some(*health),
        _ => None,
    });
    told.unwrap_or_else(|| panic!("no health: {got:?}"))
}

/// Waits for the answer to a command, then lets `ticks` ticks pass.
async fn answered(instance: &Instance, client: &mut TestClient, ticks: u64) {
    let answer = |s: &Seen| matches!(s, Seen::Message(_));
    seen_until(client, |got| got.iter().any(answer)).await;
    fought_for_ticks(instance, client, ticks).await;
}

#[tokio::test]
async fn a_hit_does_the_attack_damage_and_meets_the_armor_that_a_plugin_set() {
    let dir = plugins::package_of("orewyn_test_vitals");
    // `op` writes this file; without the key it lands in the crate's folder.
    let ops = dir.path.join("ops.json").display().to_string();
    let settings = format!("ops-file = {ops:?}\n{SURVIVAL}");
    let instance = plugins::start(&scene::add(dir.clone()), &settings).await;
    let Duel {
        instance,
        mut ann,
        mut bob,
        bob_seen,
        ..
    } = duel_on(instance, 64.0).await;

    ann.command("body strong").await.unwrap();
    answered(&instance, &mut ann, 14).await;
    ann.attack(bob_seen).await.unwrap();
    assert_eq!(health(&mut bob).await.to_bits(), 17.0_f32.to_bits());

    // 20 points of armour take 74% of a blow of 3.
    bob.command("body armored").await.unwrap();
    answered(&instance, &mut bob, 30).await;
    ann.attack(bob_seen).await.unwrap();
    let left = health(&mut bob).await;
    assert!((left - 16.22).abs() < 0.001, "{left}");
    instance.shutdown().await;
}
