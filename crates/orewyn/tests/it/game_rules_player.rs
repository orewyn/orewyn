//! The game rules that turn off a kind of damage, hide debug information and let ender
//! pearls outlive their thrower, as a client sees them.

use crate::common::scene;
use crate::common::scene::start;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Fought, Other, TestClient};

use crate::common;
use crate::environment::{hurt, stand_at, teleported, watch};
use common::building::{joined, world};
use common::inventory::{Player, some};
use common::worlds::{entity_kind, others_until, until, watch as then_a_cow};

/// As [`crate::environment::standing`] in survival, with the scene plugin.
async fn survivor_on_stone() -> (Instance, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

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
    let (instance, mut ann) = survivor_on_stone().await;
    scene::gamerule(&instance, "fall_damage", false);
    teleported(&instance, &mut ann, 73.0).await;
    fall(&mut ann).await;
    unhurt(&watch(&mut ann, 500).await);
    scene::gamerule(&instance, "fall_damage", true);
    teleported(&instance, &mut ann, 73.0).await;
    fall(&mut ann).await;
    assert_eq!(hurt(&mut ann, 1).await, [13.0]);
    instance.shutdown().await;
}

/// Sets `block` where Ann stands: with the rule off nothing hurts for `time`, and then
/// the rule on takes her to `health`.
async fn spared_in(rule: &str, (at, block): ([i32; 3], &str), time: u64, health: f32) {
    let (instance, mut ann) = survivor_on_stone().await;
    scene::gamerule(&instance, rule, false);
    scene::block(&instance, at, block);
    unhurt(&watch(&mut ann, time).await);
    scene::gamerule(&instance, rule, true);
    assert_eq!(hurt(&mut ann, 1).await, [health]);
    instance.shutdown().await;
}

#[tokio::test]
async fn fire_damage_off_spares_lava() {
    spared_in("fire_damage", ([0, 63, 0], "lava"), 1500, 16.0).await;
}

#[tokio::test]
async fn freeze_damage_off_spares_powder_snow() {
    // Long enough to freeze through, which takes 7 seconds, and to be hurt for it.
    spared_in("freeze_damage", ([0, 63, 0], "powder_snow"), 10_000, 19.0).await;
}

#[tokio::test]
async fn drowning_damage_off_spares_a_player_without_air() {
    // The air is gone after 16 seconds.
    spared_in("drowning_damage", ([0, 64, 0], "water"), 19_000, 18.0).await;
}

#[tokio::test]
async fn reduced_debug_info_is_told_when_it_changes() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    for (value, event) in [(true, 22), (false, 23)] {
        scene::gamerule(&instance, "reduced_debug_info", value);
        let told = |got: &[Other]| {
            got.iter()
                .any(|o| matches!(o, Other::Signalled(_, e) if *e == event))
        };
        let got = others_until(&mut ann, told).await;
        assert!(told(&got), "{event}: {got:?}");
    }
    instance.shutdown().await;
}

/// The entity ID of the ender pearl that appears in `got`.
fn pearl_in(got: &[Other]) -> Option<i32> {
    let pearl = entity_kind("ender_pearl");
    got.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == pearl => Some(*id),
        _ => None,
    })
}

/// Waits until the client dies.
async fn dies(client: &mut TestClient) {
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    let died = |got: &[Fought]| got.iter().any(|f| matches!(f, Fought::Died(_)));
    let got = until(client, read, died).await;
    assert!(died(&got), "{got:?}");
}

/// What Bob sees up to two cows that are summoned now, one after the other: a whole tick
/// has passed by the second.
async fn a_tick_on(instance: &Instance, bob: &mut TestClient) -> Vec<Other> {
    let mut got = then_a_cow(instance, bob, |_| true).await;
    got.extend(then_a_cow(instance, bob, |_| true).await);
    got
}

/// Ann throws a pearl almost straight up and dies while it flies. Returns whether Bob saw
/// it go away with her.
async fn pearl_goes_with_its_thrower(vanishes: bool) -> bool {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    scene::gamerule(&instance, "ender_pearls_vanish_on_death", vanishes);
    let mut ann = Player::new(joined(&instance, "Ann").await);
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.0, 63.0, 0.5).await.unwrap();
    scene::give(&instance, "Ann", "ender_pearl", 1);
    ann.until(|p| p.own.at(36) == some("ender_pearl", 1)).await;
    let look = (180.0, -85.0);
    ann.client
        .use_item(InteractionHand::MainHand, look, 1)
        .await
        .unwrap();
    let got = others_until(&mut bob, |got| pearl_in(got).is_some()).await;
    let pearl = pearl_in(&got).unwrap_or_else(|| panic!("no pearl: {got:?}"));
    scene::effect(&instance, "Ann", "instant_damage", 1, 10);
    dies(&mut ann.client).await;
    let got = a_tick_on(&instance, &mut bob).await;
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
