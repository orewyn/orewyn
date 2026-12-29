//! A hit does the damage of the attributes that a plugin set (ADR-2709).

use orewyn::tools::testclient::{Fought, TestClient};

use super::{Duel, SURVIVAL, duel_on, fought};
use crate::common::plugins;
use crate::common::worlds::seen;

/// The health that `client` is told of last.
async fn health(client: &mut TestClient) -> f32 {
    let got = fought(client).await;
    let told = got.iter().rev().find_map(|f| match f {
        Fought::Health(health) => Some(*health),
        _ => None,
    });
    told.unwrap_or_else(|| panic!("no health: {got:?}"))
}

#[tokio::test]
async fn a_hit_does_the_attack_damage_and_meets_the_armor_that_a_plugin_set() {
    let dir = plugins::package_of("orewyn_test_vitals");
    // `op` writes this file; without the key it lands in the crate's folder.
    let ops = dir.path.join("ops.json").display().to_string();
    let settings = format!("ops-file = {ops:?}\n{SURVIVAL}");
    let instance = plugins::start(&dir, &settings).await;
    let Duel {
        instance,
        mut ann,
        mut bob,
        bob_seen,
        ..
    } = duel_on(instance, 64.0).await;

    ann.command("body strong").await.unwrap();
    seen(&mut ann, 700).await;
    ann.attack(bob_seen).await.unwrap();
    assert_eq!(health(&mut bob).await.to_bits(), 17.0_f32.to_bits());

    // 20 points of armour take 74% of a blow of 3.
    bob.command("body armored").await.unwrap();
    seen(&mut bob, 1500).await;
    ann.attack(bob_seen).await.unwrap();
    let left = health(&mut bob).await;
    assert!((left - 16.22).abs() < 0.001, "{left}");
    instance.shutdown().await;
}
