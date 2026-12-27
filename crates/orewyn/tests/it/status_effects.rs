//! Status effects: the client sees each one start and end, what it changes, and others see
//! its particles (issue #199).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;
use crate::mobs_hurt::{config, next, ranch};
use common::building::{joined, start, world};
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Effected, Other, TestClient};

// IDs in vanilla's registries.
const SPEED: i32 = 0;
const REGENERATION: i32 = 9;
const POISON: i32 = 18;
const HEALTH_BOOST: i32 = 20;
const ABSORPTION: i32 = 21;
const SPEED_COLOR: i32 = 0xff33_ebff_u32.cast_signed();

async fn ann() -> (Instance, TestClient) {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.effected_for(Duration::from_millis(300)).await.unwrap();
    (instance, ann)
}

async fn watch(client: &mut TestClient, ms: u64) -> Vec<Effected> {
    client
        .effected_for(Duration::from_millis(ms))
        .await
        .unwrap()
}

fn started(got: &[Effected], id: i32) -> Option<(i32, i32, i8)> {
    got.iter().find_map(|e| match *e {
        Effected::Started {
            effect,
            amplifier,
            duration,
            flags,
        } if effect == id => Some((amplifier, duration, flags)),
        _ => None,
    })
}

fn colors(got: &[Effected]) -> Option<&[i32]> {
    got.iter().rev().find_map(|e| match e {
        Effected::Particles { colors, .. } => Some(colors.as_slice()),
        _ => None,
    })
}

fn modifiers(got: &[Effected]) -> Vec<Vec<f64>> {
    got.iter()
        .filter_map(|e| match e {
            Effected::Attribute { amounts, .. } => Some(amounts.clone()),
            _ => None,
        })
        .collect()
}

fn health(got: &[Effected]) -> Option<f32> {
    got.iter().rev().find_map(|e| match e {
        Effected::Health(h) => Some(*h),
        _ => None,
    })
}

#[tokio::test]
async fn an_effect_starts_and_ends_with_its_speed_and_particles() {
    let (instance, mut ann) = ann().await;
    let mut bob = joined(&instance, "Bob").await;
    watch(&mut ann, 300).await;
    watch(&mut bob, 300).await;
    instance.command("effect give Ann speed 2 1");
    let got = watch(&mut ann, 500).await;
    // Visible with its icon.
    assert_eq!(started(&got, SPEED), Some((1, 40, 6)), "{got:?}");
    assert_eq!(modifiers(&got), [vec![f64::from(0.2_f32) * 2.0]], "{got:?}");
    assert_eq!(colors(&got), Some([SPEED_COLOR].as_slice()), "{got:?}");
    let other = watch(&mut bob, 100).await;
    assert_eq!(colors(&other), Some([SPEED_COLOR].as_slice()), "{other:?}");
    let got = watch(&mut ann, 2_500).await;
    assert!(got.contains(&Effected::Ended(SPEED)), "{got:?}");
    assert_eq!(modifiers(&got), [Vec::<f64>::new()], "{got:?}");
    assert_eq!(colors(&got), Some([].as_slice()), "{got:?}");
    // The client counts down itself.
    assert_eq!(started(&got, SPEED), None, "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn poison_hurts_and_clear_takes_the_effects_away() {
    let (instance, mut ann) = ann().await;
    instance.command("effect give Ann poison infinite 3 true");
    let got = watch(&mut ann, 1_500).await;
    // No particles were asked for.
    assert_eq!(started(&got, POISON), Some((3, -1, 4)), "{got:?}");
    assert!(health(&got).is_some_and(|h| h < 20.0), "{got:?}");
    instance.command("effect clear Ann poison");
    let got = watch(&mut ann, 500).await;
    assert!(got.contains(&Effected::Ended(POISON)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn health_boost_and_absorption_change_the_hearts() {
    let (instance, mut ann) = ann().await;
    instance.command("effect give Ann health_boost 30");
    instance.command("effect give Ann absorption 30 1");
    let got = watch(&mut ann, 500).await;
    assert!(started(&got, HEALTH_BOOST).is_some(), "{got:?}");
    assert!(started(&got, ABSORPTION).is_some(), "{got:?}");
    assert!(got.contains(&Effected::Absorption(8.0)), "{got:?}");
    instance.command("effect clear Ann");
    let got = watch(&mut ann, 500).await;
    assert!(got.contains(&Effected::Ended(HEALTH_BOOST)), "{got:?}");
    assert!(got.contains(&Effected::Absorption(0.0)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_returns_has_its_effects_still() {
    let dir = tempfile::tempdir().unwrap();
    let instance = start(&world("survival", 0.5, Some(dir.path())), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("effect give Ann speed infinite");
    watch(&mut ann, 500).await;
    drop(ann);
    tokio::time::sleep(Duration::from_millis(500)).await;
    // Not `joined`, which drops what comes with the first chunks.
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = watch(&mut ann, 2_000).await;
    assert_eq!(started(&got, SPEED), Some((0, -1, 6)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn death_ends_the_effects() {
    let (instance, mut ann) = ann().await;
    instance.command("effect give Ann speed infinite");
    watch(&mut ann, 300).await;
    instance.command("effect give Ann instant_damage 1 5");
    let got = watch(&mut ann, 700).await;
    assert!(got.contains(&Effected::Ended(SPEED)), "{got:?}");
    assert_eq!(colors(&got), Some([].as_slice()), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_golden_apple_gives_its_effects_and_they_show() {
    let (instance, mut ann) = ann().await;
    instance.command("give Ann golden_apple");
    watch(&mut ann, 300).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    let got = watch(&mut ann, 2_500).await;
    assert!(started(&got, REGENERATION).is_some(), "{got:?}");
    assert!(got.contains(&Effected::Absorption(4.0)), "{got:?}");
    instance.shutdown().await;
}

/// The metadata indices of the shared flags and the health, and the flag of invisibility.
const FLAGS: u8 = 0;
const HEALTH: u8 = 9;
const INVISIBLE: i8 = 0x20;

/// The last value of the metadata `index` of `id` that was seen.
fn described(seen: &[Other], id: i32, index: u8) -> Option<&EntityDataValue> {
    let values = seen.iter().filter_map(|o| match o {
        Other::Described { id: of, values } if *of == id => Some(values),
        _ => None,
    });
    let mut wanted = values.flatten().filter(|(i, _)| *i == index);
    wanted.next_back().map(|(_, value)| value)
}

#[tokio::test]
async fn effect_gives_a_mob_effects_takes_them_away_and_kills_it() {
    let (instance, mut ann, cow) = ranch(&config(None)).await;
    let flags = |seen: &[Other], wanted: i8| {
        let value = described(seen, cow, FLAGS);
        matches!(value, Some(EntityDataValue::Byte { value }) if *value & INVISIBLE == wanted)
    };

    instance.command("effect give @e[type=cow] invisibility infinite");
    next(&mut ann, |s| flags(s, INVISIBLE)).await;
    // Without targets it acts on who runs it, a mob too.
    instance.command("execute as @e[type=cow] run effect clear");
    next(&mut ann, |s| flags(s, 0)).await;

    instance.command("effect give @e[type=cow] instant_damage 1 0");
    next(&mut ann, |s| {
        matches!(described(s, cow, HEALTH), Some(EntityDataValue::Float { value }) if *value < 10.0)
    })
    .await;
    instance.command("effect give @e[type=cow] instant_damage 1 10");
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&cow));
    next(&mut ann, |s| s.iter().any(gone)).await;
    instance.shutdown().await;
}
