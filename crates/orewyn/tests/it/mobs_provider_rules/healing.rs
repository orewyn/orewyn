//! Food of a plugin's wolf (`test:herd`): beef heals a tamed one that is hurt and then has
//! it fall in love, and a wild one does not take it.

use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use crate::common::clock::{InGame, hurry};
use crate::common::mobs::herd_world;
use crate::common::worlds::{entity_kind, no_others_for, others_until};
use crate::mobs_taming;

/// The metadata index of the health of a mob, and the entity event of the hearts of love.
const HEALTH: u8 = 9;
const LOVE: i8 = 18;

/// The healths that the client was told the mob has, in turn.
pub(super) fn healths(seen: &[Other], mob: i32) -> impl Iterator<Item = f32> {
    seen.iter()
        .filter_map(move |o| match o {
            Other::Described { id, values } if *id == mob => Some(values),
            _ => None,
        })
        .flatten()
        .filter_map(|v| match v {
            (HEALTH, EntityDataValue::Float { value }) => Some(*value),
            _ => None,
        })
}

/// Whether the client was told that the mob now has `health`.
pub(super) fn has(seen: &[Other], mob: i32, health: f32) -> bool {
    healths(seen, mob).any(|h| h.to_bits() == health.to_bits())
}

/// Waits for `done`, and returns what the client saw until then.
pub(super) async fn wait(ann: &mut TestClient, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
    let got = others_until(ann, &done).await;
    assert!(done(&got), "{got:?}");
    got
}

/// Brings the wolf, which may have walked off, back to Ann.
pub(super) async fn fetch(instance: &Instance, ann: &mut TestClient) {
    scene::teleport(instance, "@e[type=wolf,limit=1]", [1.5, 63.0, 0.5]);
    ann.others_in(Duration::from_millis(200)).await.unwrap();
}

/// Has Ann use the beef in her second slot on the wolf.
async fn offer(instance: &Instance, ann: &mut TestClient, wolf: i32) {
    ann.select_slot(1).await.unwrap();
    fetch(instance, ann).await;
    ann.use_entity(wolf, InteractionHand::MainHand)
        .await
        .unwrap();
}

/// Has Ann hit the wolf once with the diamond sword in her first slot, and returns what she
/// saw until the wolf's health was one that `hurt` takes.
pub(super) async fn hit(
    instance: &Instance,
    ann: &mut TestClient,
    wolf: i32,
    hurt: impl Fn(f32) -> bool,
) -> Vec<Other> {
    ann.select_slot(0).await.unwrap();
    // The sword has to charge, or it takes less than 7 of the health.
    ann.others_in(Duration::from_secs(5)).await.unwrap();
    fetch(instance, ann).await;
    ann.attack(wolf).await.unwrap();
    wait(ann, |got| healths(got, wolf).any(&hurt)).await
}

#[tokio::test]
async fn beef_heals_a_hurt_tamed_wolf_and_then_has_it_fall_in_love() {
    hurry();
    let (instance, mut ann) = herd_world().await;
    let wolf = mobs_taming::tame(&instance, &mut ann, "").await;
    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "diamond_sword", 1);
    scene::give(&instance, "Ann", "beef", 3);
    // Of its 10 health, 3 are left.
    hit(&instance, &mut ann, wolf, |h| {
        h.to_bits() == 3.0_f32.to_bits()
    })
    .await;
    for health in [9.0, 10.0] {
        offer(&instance, &mut ann, wolf).await;
        wait(&mut ann, |got| has(got, wolf, health)).await;
    }
    offer(&instance, &mut ann, wolf).await;
    wait(&mut ann, |got| got.contains(&Other::Signalled(wolf, LOVE))).await;
    // All three are used up, so the hurt wolf gets nothing more.
    hit(&instance, &mut ann, wolf, |h| h < 10.0).await;
    offer(&instance, &mut ann, wolf).await;
    let healed = |o: &Other| healths(std::slice::from_ref(o), wolf).next().is_some();
    no_others_for(&mut ann, 1_000, healed).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_wild_wolf_whose_food_is_for_tamed_ones_takes_none() {
    let (instance, mut ann) = herd_world().await;
    scene::give(&instance, "Ann", "diamond_sword", 1);
    scene::give(&instance, "Ann", "beef", 1);
    scene::summon(&instance, "wolf", [1.5, 63.0, 0.5], "{}");
    let kind = entity_kind("wolf");
    let spawned = |got: &[Other]| {
        got.iter().find_map(|o| match o {
            Other::Spawned { id, kind: k, .. } if *k == kind => Some(*id),
            _ => None,
        })
    };
    let got = wait(&mut ann, |got| spawned(got).is_some()).await;
    let wolf = spawned(&got).unwrap();
    hit(&instance, &mut ann, wolf, |h| h < 10.0).await;
    offer(&instance, &mut ann, wolf).await;
    let took = |o: &Other| {
        *o == Other::Signalled(wolf, LOVE)
            || healths(std::slice::from_ref(o), wolf).next().is_some()
    };
    no_others_for(&mut ann, 1_000, took).await;
    instance.shutdown().await;
}
