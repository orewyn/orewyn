//! Armadillos: a client sees one roll up near a sprinting player and unroll when it is
//! calm, and hits it while it is rolled up.

use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, start};
use common::worlds::others_nothing_for;

use crate::mobs_hurt::{config, next, spawned};

/// The index of the state of an armadillo, and two of the states.
const STATE: u8 = 18;
const IDLE: i32 = 0;
const SCARED: i32 = 2;

/// Whether it is seen that `of` is in `state`.
fn shows(seen: &[Other], of: i32, state: i32) -> bool {
    let wanted = (
        STATE,
        EntityDataValue::ArmadilloState {
            value: orewyn::protocol::VarInt(state),
        },
    );
    seen.iter().any(
        |o| matches!(o, Other::Described { id, values } if *id == of && values.contains(&wanted)),
    )
}

async fn armadillo_and(ann: &mut TestClient, instance: &orewyn::instance::Instance) -> i32 {
    instance.command("summon armadillo 3.5 63 0.5");
    let seen = next(ann, |s| !spawned(s, "armadillo").is_empty()).await;
    spawned(&seen, "armadillo")[0]
}

#[tokio::test]
async fn an_armadillo_rolls_up_near_a_sprinter_and_unrolls_when_it_is_calm() {
    let instance = start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let armadillo = armadillo_and(&mut ann, &instance).await;

    ann.sprint(true).await.unwrap();
    next(&mut ann, |s| shows(s, armadillo, SCARED)).await;
    ann.sprint(false).await.unwrap();

    next(&mut ann, |s| shows(s, armadillo, IDLE)).await;
    instance.shutdown().await;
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
    seen.extend(others_nothing_for(&mut ann, 2_000, |o| *o == death).await);

    assert!(!seen.contains(&death), "{seen:#?}");
    instance.shutdown().await;
}
