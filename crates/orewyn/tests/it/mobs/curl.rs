//! Armadillos: a client hits one, which rolls up and takes less damage.

use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, start};
use common::worlds::no_others_for;

use crate::mobs_hurt::{config, next, spawned};

async fn armadillo_and(ann: &mut TestClient, instance: &orewyn::instance::Instance) -> i32 {
    instance.command("summon armadillo 3.5 63 0.5");
    let seen = next(ann, |s| !spawned(s, "armadillo").is_empty()).await;
    spawned(&seen, "armadillo")[0]
}

#[tokio::test]
async fn a_rolled_up_armadillo_takes_less_damage() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    let armadillo = armadillo_and(&mut ann, &instance).await;

    // The first swing rolls it up. It has 12 health and the sword takes 6, so two swings
    // would kill an open one, and a rolled up one takes 2.5 of the second.
    let mut seen = Vec::new();
    for _ in 0..2 {
        ann.others_in(Duration::from_millis(900)).await.unwrap();
        instance.command("tp Ann @e[type=armadillo,limit=1]");
        ann.others_in(Duration::from_millis(200)).await.unwrap();
        ann.attack(armadillo).await.unwrap();
        seen.extend(next(&mut ann, |s| s.contains(&Other::Damaged(armadillo))).await);
    }
    let death = Other::Signalled(armadillo, 3);
    seen.extend(no_others_for(&mut ann, 2_000, |o| *o == death).await);

    assert!(!seen.contains(&death), "{seen:#?}");
    instance.shutdown().await;
}
