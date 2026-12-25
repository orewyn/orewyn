//! The game rules that turn off a kind of damage, hide debug information and let ender
//! pearls outlive their thrower, as a client sees them.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use crate::environment::{hurt, stand_at, standing, teleported, watch};
use common::building::{joined, start, world};

fn unhurt(got: &[Fought]) {
    let lost = got.iter().any(|f| matches!(f, Fought::Health(_)));
    assert!(!lost, "{got:?}");
}

async fn fall(client: &mut TestClient) {
    stand_at(client, 68.0, false).await;
    watch(client, 100).await;
    stand_at(client, 63.0, true).await;
}

#[tokio::test]
async fn fall_damage_off_spares_a_fall() {
    let (instance, mut ann) = standing("survival").await;
    instance.command("gamerule fall_damage false");
    teleported(&instance, &mut ann, 73.0).await;
    fall(&mut ann).await;
    unhurt(&watch(&mut ann, 500).await);
    instance.command("gamerule fall_damage true");
    teleported(&instance, &mut ann, 73.0).await;
    fall(&mut ann).await;
    assert_eq!(hurt(&mut ann, 1).await, [13.0]);
    instance.shutdown().await;
}

/// Sets `block` where Ann stands: with the rule off nothing hurts for `time`, and then
/// the rule on takes her to `health`.
async fn spared_in(rule: &str, block: &str, time: u64, health: f32) {
    let (instance, mut ann) = standing("survival").await;
    instance.command(&format!("gamerule {rule} false"));
    instance.command(block);
    unhurt(&watch(&mut ann, time).await);
    instance.command(&format!("gamerule {rule} true"));
    assert_eq!(hurt(&mut ann, 1).await, [health]);
    instance.shutdown().await;
}

#[tokio::test]
async fn fire_damage_off_spares_lava() {
    spared_in("fire_damage", "setblock 0 63 0 lava", 1500, 16.0).await;
}

#[tokio::test]
async fn freeze_damage_off_spares_powder_snow() {
    // Long enough to freeze through, which takes 7 seconds, and to be hurt for it.
    spared_in("freeze_damage", "setblock 0 63 0 powder_snow", 10_000, 19.0).await;
}

#[tokio::test]
async fn drowning_damage_off_spares_a_player_without_air() {
    // The air is gone after 16 seconds.
    spared_in("drowning_damage", "setblock 0 64 0 water", 19_000, 18.0).await;
}

#[tokio::test]
async fn reduced_debug_info_is_told_when_it_changes() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for (value, event) in [(true, 22), (false, 23)] {
        instance.command(&format!("gamerule reduced_debug_info {value}"));
        let got = ann.others_for(Duration::from_millis(500)).await.unwrap();
        let told = got
            .iter()
            .any(|o| matches!(o, Other::Signalled(_, e) if *e == event));
        assert!(told, "{event}: {got:?}");
    }
    instance.shutdown().await;
}

/// Ann throws a pearl almost straight up and dies while it flies. Returns whether Bob saw
/// it go away with her.
async fn pearl_goes_with_its_thrower(vanishes: bool) -> bool {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    instance.command(&format!("gamerule ender_pearls_vanish_on_death {vanishes}"));
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    instance.command("give Ann ender_pearl");
    ann.others_for(Duration::from_millis(600)).await.unwrap();
    bob.others_for(Duration::from_millis(300)).await.unwrap();
    let look = (180.0, -85.0);
    ann.use_item(InteractionHand::MainHand, look, 1)
        .await
        .unwrap();
    let got = bob.others_for(Duration::from_millis(300)).await.unwrap();
    let pearl = got
        .iter()
        .find_map(|o| match o {
            Other::Spawned { id, .. } => Some(*id),
            _ => None,
        })
        .unwrap_or_else(|| panic!("no pearl: {got:?}"));
    instance.command("effect give Ann instant_damage 1 10");
    let got = bob.others_for(Duration::from_millis(500)).await.unwrap();
    instance.shutdown().await;
    got.iter()
        .any(|o| matches!(o, Other::Removed(ids) if ids.contains(&pearl)))
}

#[tokio::test]
async fn a_pearl_vanishes_with_its_dead_thrower() {
    assert!(pearl_goes_with_its_thrower(true).await);
}

#[tokio::test]
async fn a_pearl_outlives_its_thrower_when_the_rule_is_off() {
    assert!(!pearl_goes_with_its_thrower(false).await);
}
