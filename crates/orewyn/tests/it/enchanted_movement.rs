//! What the enchantments on armour do for moving and breathing (issue #665).

use crate::common::fights::fought_for_ticks;
use crate::common::scene;
use crate::common::scene_fight;
use orewyn::instance::Instance;
use orewyn::tools::testclient::Fought;
use orewyn::tools::testclient::protocol::generated::types::ContainerInput;

use crate::common;
use crate::enchanted_tools::{ann, equip};
use common::building::{passes, world};
use common::inventory::Player;

/// Numbers in the enchantment and attribute registries.
const DEPTH_STRIDER: i32 = 7;
const FROST_WALKER: i32 = 14;
const RESPIRATION: i32 = 31;
const SOUL_SPEED: i32 = 36;
const SWIFT_SNEAK: i32 = 38;
const MOVEMENT_EFFICIENCY: i32 = 25;
const MOVEMENT_SPEED: i32 = 26;
const SNEAKING_SPEED: i32 = 31;
const WATER_MOVEMENT_EFFICIENCY: i32 = 37;

const HEAD: i16 = 5;
const LEGS: i16 = 7;
const FEET: i16 = 8;

/// The amounts of the modifiers of one attribute, as the client was last told.
fn told(player: &Player, attribute: i32) -> Vec<f64> {
    player
        .attributes
        .get(&attribute)
        .cloned()
        .unwrap_or_default()
}

fn near(amounts: &[f64], wanted: f64) -> bool {
    matches!(amounts, [only] if (only - wanted).abs() < 1.0e-6)
}

async fn standing() -> (Instance, Player) {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let player = ann(&instance).await;
    (instance, player)
}

#[tokio::test]
async fn depth_strider_and_swift_sneak_are_told_to_the_client() {
    let (instance, mut ann) = standing().await;
    equip(
        &instance,
        &mut ann,
        FEET,
        "diamond_boots",
        (DEPTH_STRIDER, 3),
        0,
    )
    .await;
    equip(
        &instance,
        &mut ann,
        LEGS,
        "diamond_leggings",
        (SWIFT_SNEAK, 3),
        0,
    )
    .await;
    ann.until(|a| {
        near(&told(a, WATER_MOVEMENT_EFFICIENCY), 1.0) && near(&told(a, SNEAKING_SPEED), 0.45)
    })
    .await;
    let water = told(&ann, WATER_MOVEMENT_EFFICIENCY);
    assert!(near(&water, 1.0), "{water:?}");
    let sneak = told(&ann, SNEAKING_SPEED);
    assert!(near(&sneak, 0.45), "{sneak:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_item_that_is_taken_off_takes_its_attributes_with_it() {
    let (instance, mut ann) = standing().await;
    let strider = (DEPTH_STRIDER, 3);
    equip(&instance, &mut ann, FEET, "diamond_boots", strider, 0).await;
    ann.until(|a| near(&told(a, WATER_MOVEMENT_EFFICIENCY), 1.0))
        .await;
    ann.click(0, FEET, 0, ContainerInput::Pickup).await;
    ann.until(|a| told(a, WATER_MOVEMENT_EFFICIENCY).is_empty())
        .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn soul_speed_is_there_on_soul_sand_and_gone_on_stone() {
    let (instance, mut ann) = standing().await;
    scene::block(&instance, [0, 62, 2], "soul_sand");
    equip(
        &instance,
        &mut ann,
        FEET,
        "diamond_boots",
        (SOUL_SPEED, 1),
        0,
    )
    .await;
    ann.stays(300, |a| told(a, MOVEMENT_EFFICIENCY).is_empty())
        .await;
    ann.client.move_to(0.5, 62.875, 2.5).await.unwrap();
    ann.until(|a| told(a, MOVEMENT_EFFICIENCY) == [1.0] && near(&told(a, MOVEMENT_SPEED), 0.040_5))
        .await;
    let speed = told(&ann, MOVEMENT_SPEED);
    assert!(near(&speed, 0.040_5), "{speed:?}");
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    ann.until(|a| told(a, MOVEMENT_EFFICIENCY).is_empty() && told(a, MOVEMENT_SPEED).is_empty())
        .await;
    assert!(told(&ann, MOVEMENT_SPEED).is_empty());
    instance.shutdown().await;
}

#[tokio::test]
async fn frost_walker_freezes_the_water_beside_a_walker() {
    let (instance, mut ann) = standing().await;
    scene::block(&instance, [2, 62, 2], "water");
    equip(
        &instance,
        &mut ann,
        FEET,
        "diamond_boots",
        (FROST_WALKER, 2),
        0,
    )
    .await;
    ann.client.move_to(0.5, 63.0, 1.5).await.unwrap();
    passes(&mut ann.client, [2, 62, 2], "frosted_ice").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn respiration_keeps_most_of_the_air_under_water() {
    let (instance, mut ann) = standing().await;
    equip(
        &instance,
        &mut ann,
        HEAD,
        "diamond_helmet",
        (RESPIRATION, 3),
        0,
    )
    .await;
    scene::fill(&instance, [-2, 63, -2], [2, 64, 2], "water");
    scene_fight::done(&instance, &mut ann.client).await;
    let got = fought_for_ticks(&instance, &mut ann.client, 60).await;
    let air: Vec<i32> = got
        .iter()
        .filter_map(|f| match f {
            Fought::Air(a) => Some(*a),
            _ => None,
        })
        .collect();
    // Without it three seconds cost 60 ticks of air; with level 3 about 15.
    assert!(
        air.last().is_some_and(|a| (260..300).contains(a)),
        "{air:?}"
    );
    instance.shutdown().await;
}
