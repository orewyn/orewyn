//! Players throw and drink potions, and clients see their effects (issues #645 and #790).

mod deaths;
pub(crate) mod mobs;
/// Ominous bottles.
mod ominous;
/// Water bottles and the mobs that water hurts.
mod water;

use crate::common::fights::effects_until;
use crate::common::worlds::fought_until;
use orewyn::instance::Instance;
use orewyn::protocol::PrefixedVec;
use orewyn::protocol::VarInt;
use orewyn::protocol::generated::types::{DataComponent, InteractionHand, PotionContents};
use orewyn::tools::testclient::{Effected, Fought, Other, TestClient};

use crate::common;
use common::building::{HOTBAR, item, joined, registry_id, start, world};
use common::inventory::{Player, some};
use common::setups::fill_in_survival;
use common::worlds::{entity_kind, others_until};

// IDs in vanilla's mob effect registry.
const SPEED: i32 = 0;
/// Looks down, so that the potion bursts at the thrower's feet.
const DOWN: (f32, f32) = (0.0, 90.0);

/// Puts a potion of `potion` into `slot` of Ann, who is in survival afterwards.
pub(crate) async fn hold(
    instance: &Instance,
    ann: &mut TestClient,
    slot: i16,
    kind: &str,
    potion: &str,
) {
    hold_with(instance, ann, slot, kind, potion_of(potion)).await;
}

/// The contents of an item that holds `potion`.
pub(crate) fn potion_of(potion: &str) -> DataComponent {
    DataComponent::PotionContents {
        value: PotionContents {
            potion: Some(VarInt(registry_id("potion", potion))),
            custom_color: None,
            custom_effects: PrefixedVec::default(),
            custom_name: None,
        },
    }
}

/// Puts a potion item with `contents` into `slot` of Ann, who is in survival afterwards.
pub(crate) async fn hold_with(
    instance: &Instance,
    ann: &mut TestClient,
    slot: i16,
    kind: &str,
    contents: DataComponent,
) {
    fill_in_survival(instance, ann, slot, kind, vec![contents]).await;
}

/// Ann with a potion of `potion` in her hand, and Bob two blocks to the east.
async fn pair(kind: &str, potion: &str) -> (Instance, TestClient, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(2.5, 63.0, 0.5).await.unwrap();
    hold(&instance, &mut ann, HOTBAR, kind, potion).await;
    (instance, ann, bob)
}

pub(crate) async fn throw(client: &mut TestClient, look: (f32, f32)) {
    client
        .use_item(InteractionHand::MainHand, look, 1)
        .await
        .unwrap();
}

fn speed(got: &[Effected]) -> Option<(i32, i32)> {
    got.iter().find_map(|e| match *e {
        Effected::Started {
            effect: SPEED,
            amplifier,
            duration,
            ..
        } => Some((amplifier, duration)),
        _ => None,
    })
}

async fn drink(client: &mut TestClient, sequence: i32) {
    client
        .use_item(InteractionHand::MainHand, (0.0, 0.0), sequence)
        .await
        .unwrap();
}

/// Waits until the client's player has speed.
async fn sped(client: &mut TestClient) -> Vec<Effected> {
    effects_until(client, |got| speed(got).is_some()).await
}

#[tokio::test]
async fn a_drunk_potion_gives_its_full_effect() {
    let (instance, mut ann, _bob) = pair("potion", "swiftness").await;
    drink(&mut ann, 1).await;
    let got = sped(&mut ann).await;
    assert_eq!(speed(&got), Some((0, 3600)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_drunk_potion_leaves_a_glass_bottle() {
    let (instance, ann, _bob) = pair("potion", "water").await;
    let mut ann = Player::new(ann);
    drink(&mut ann.client, 1).await;
    let slot = usize::try_from(HOTBAR).unwrap();
    let bottle = some("glass_bottle", 1);
    ann.until(|a| a.own.at(slot) == bottle).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_drunk_potion_of_harming_hurts() {
    let (instance, mut ann, _bob) = pair("potion", "harming").await;
    drink(&mut ann, 1).await;
    let hurt =
        |got: &[Fought]| got.contains(&Fought::Health(14.0)) && got.contains(&Fought::Consumed);
    let got = fought_until(&mut ann, hurt).await;
    assert!(hurt(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_drink_that_kills_leaves_no_bottle_with_the_dead() {
    let (instance, mut ann, _bob) = pair("potion", "strong_harming").await;
    hold(&instance, &mut ann, HOTBAR + 1, "potion", "strong_harming").await;
    let mut ann = Player::new(ann);
    let (bottle, potion) = (item("glass_bottle"), item("potion"));
    // Twelve damage each: the second one kills, and empties the inventory.
    ann.client.select_slot(0).await.unwrap();
    drink(&mut ann.client, 1).await;
    ann.until(|a| a.own.total(bottle) == 1 && a.own.total(potion) == 1)
        .await;
    ann.client.select_slot(1).await.unwrap();
    drink(&mut ann.client, 2).await;
    let empty = |a: &Player| a.own.total(bottle) == 0 && a.own.total(potion) == 0;
    ann.until(empty).await;
    ann.stays(1_000, empty).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_splash_gives_its_effect_by_distance() {
    let (instance, mut ann, mut bob) = pair("splash_potion", "swiftness").await;
    throw(&mut ann, DOWN).await;
    let near = sped(&mut ann).await;
    let far = sped(&mut bob).await;
    let (_, near) = speed(&near).unwrap_or_else(|| panic!("no speed: {near:?}"));
    let (_, far) = speed(&far).unwrap_or_else(|| panic!("no speed: {far:?}"));
    // Three minutes at the middle of the splash, less further out.
    assert!((3000..=3600).contains(&near), "{near}");
    assert!((1000..near).contains(&far), "{far} {near}");
    instance.shutdown().await;
}

/// The first health below the full one.
fn hurt_to(got: &[Fought]) -> Option<f32> {
    got.iter().find_map(|f| match f {
        Fought::Health(h) if *h < 20.0 => Some(*h),
        _ => None,
    })
}

#[tokio::test]
async fn a_splash_of_harming_hurts() {
    let (instance, mut ann, mut bob) = pair("splash_potion", "harming").await;
    throw(&mut ann, DOWN).await;
    let got = fought_until(&mut bob, |got| hurt_to(got).is_some()).await;
    assert!(hurt_to(&got).is_some_and(|h| h > 13.0), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lingering_potion_leaves_a_cloud_that_gives_its_effect() {
    let (instance, mut ann, mut bob) = pair("lingering_potion", "swiftness").await;
    throw(&mut ann, DOWN).await;
    let cloud = entity_kind("area_effect_cloud");
    let shown = |got: &[Other]| {
        got.iter()
            .any(|o| matches!(o, Other::Spawned { kind, .. } if *kind == cloud))
    };
    let got = others_until(&mut bob, shown).await;
    assert!(shown(&got), "no cloud: {got:?}");
    // It waits half a second before it gives anything.
    let got = sped(&mut ann).await;
    assert_eq!(speed(&got), Some((0, 900)), "{got:?}");
    instance.shutdown().await;
}
