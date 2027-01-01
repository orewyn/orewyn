//! Splash and lingering potions and tipped arrows on farm animals (issue #1272).

use crate::common::clock::InGame;
use crate::common::{scene, scene_fight};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{
    DataComponent, EntityDataValue, MobEffectDetails, MobEffectInstance, PotionContents,
};
use orewyn::protocol::{PrefixedVec, VarInt};
use orewyn::tools::testclient::{Other, TestClient};

use crate::bows::shoot;
use crate::common::building::{HOTBAR, joined, registry_id};
use crate::common::worlds::others_until;
use crate::mobs_hurt::{config, next, ranch, spawned};
use crate::potions::{hold, hold_with, potion_of, throw};

/// The entity data indices of the shared flags, the health and the effect particles.
const FLAGS: u8 = 0;
const HEALTH: u8 = 9;
const PARTICLES: u8 = 10;
const INVISIBLE: i8 = 0x20;
/// Looks down, so that the potion bursts at the thrower's feet, beside the cow.
const DOWN: (f32, f32) = (0.0, 90.0);
fn values(seen: &[Other], cow: i32, index: u8) -> impl Iterator<Item = &EntityDataValue> {
    seen.iter()
        .filter_map(move |o| match o {
            Other::Described { id, values } if *id == cow => Some(values),
            _ => None,
        })
        .flatten()
        .filter(move |(i, _)| *i == index)
        .map(|(_, v)| v)
}

fn health(seen: &[Other], cow: i32) -> Option<f32> {
    values(seen, cow, HEALTH)
        .filter_map(|v| match v {
            EntityDataValue::Float { value } => Some(*value),
            _ => None,
        })
        .last()
}

/// The number of effect particles that the cow shows now.
pub(crate) fn particles(seen: &[Other], cow: i32) -> Option<usize> {
    values(seen, cow, PARTICLES)
        .filter_map(|v| match v {
            EntityDataValue::Particles { value } => Some(value.len()),
            _ => None,
        })
        .last()
}

/// Ann with a `kind` of `potion` beside a cow.
async fn beside(kind: &str, potion: &str) -> (Instance, TestClient, i32) {
    let (instance, mut ann, cow) = ranch(&(scene::line() + &config(None))).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    hold(&instance, &mut ann, HOTBAR, kind, potion).await;
    (instance, ann, cow)
}

/// A splash potion of one effect of `ticks` at level `amplifier + 1`.
fn custom(effect: &str, amplifier: i32, ticks: i32) -> DataComponent {
    let details = MobEffectDetails {
        amplifier: VarInt(amplifier),
        duration: VarInt(ticks),
        ambient: false,
        show_particles: true,
        show_icon: true,
        hidden_effect: None,
    };
    let effect = MobEffectInstance {
        effect: VarInt(registry_id("mob_effect", effect)),
        details,
    };
    DataComponent::PotionContents {
        value: PotionContents {
            potion: None,
            custom_color: None,
            custom_effects: PrefixedVec::new(vec![effect]).unwrap(),
            custom_name: None,
        },
    }
}

/// Puts the cow, which wanders, beside Ann, throws at her feet and gives what is seen until
/// `done` holds.
async fn splash(
    instance: &Instance,
    ann: &mut TestClient,
    done: impl Fn(&[Other]) -> bool,
) -> Vec<Other> {
    scene::teleport(instance, "@e[type=cow,limit=1]", [1.5, 63.0, 0.5]);
    throw(ann, DOWN).await;
    others_until(ann, done).await
}

/// Whether the cow shows that it is invisible.
fn hidden(seen: &[Other], cow: i32) -> bool {
    values(seen, cow, FLAGS).any(|v| match v {
        EntityDataValue::Byte { value } => value & INVISIBLE != 0,
        _ => false,
    })
}

#[tokio::test]
async fn a_splash_of_harming_hurts_a_cow_and_healing_heals_it() {
    let (instance, mut ann, cow) = beside("splash_potion", "harming").await;
    let harmed =
        |s: &[Other]| s.contains(&Other::Damaged(cow)) && health(s, cow).is_some_and(|h| h < 10.0);
    let seen = splash(&instance, &mut ann, harmed).await;
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    let hurt = health(&seen, cow).unwrap();
    assert!((1.0..10.0).contains(&hurt), "{hurt}");

    hold(&instance, &mut ann, HOTBAR, "splash_potion", "healing").await;
    let better = |s: &[Other]| health(s, cow).is_some_and(|h| h > hurt);
    let seen = splash(&instance, &mut ann, better).await;
    let healed = health(&seen, cow).unwrap();
    assert!(healed > hurt, "{healed} {hurt}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_poison_shows_its_particles_hurts_and_runs_out() {
    let (instance, mut ann, cow) = beside("splash_potion", "water").await;
    let poison = custom("poison", 1, 100);
    hold_with(&instance, &mut ann, HOTBAR, "splash_potion", poison).await;
    let shows = |s: &[Other]| particles(s, cow) == Some(1);
    let seen = splash(&instance, &mut ann, shows).await;
    assert_eq!(particles(&seen, cow), Some(1), "{seen:#?}");
    let over = |s: &[Other]| {
        s.contains(&Other::Damaged(cow))
            && health(s, cow).is_some_and(|h| h < 10.0)
            && particles(s, cow) == Some(0)
    };
    let seen = others_until(&mut ann, over).await;
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    assert!(health(&seen, cow).is_some_and(|h| h < 10.0), "{seen:#?}");
    assert_eq!(particles(&seen, cow), Some(0), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn an_invisibility_hides_a_cow() {
    let (instance, mut ann, cow) = beside("splash_potion", "invisibility").await;
    let seen = splash(&instance, &mut ann, |s| hidden(s, cow)).await;
    assert!(hidden(&seen, cow), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lingering_potion_gives_its_effect_to_a_cow() {
    let (instance, mut ann, cow) = beside("lingering_potion", "slowness").await;
    let shows = |s: &[Other]| particles(s, cow) == Some(1);
    let seen = splash(&instance, &mut ann, shows).await;
    assert_eq!(particles(&seen, cow), Some(1), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_tipped_arrow_gives_its_effect_to_a_cow() {
    let instance = scene::start(&config(None), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::stack(&instance, "Ann", "bow");
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    // `NoAI` holds the cow in the line of fire. One that wanders up to Ann lets the arrow
    // pass over its back.
    scene::summon(&instance, "cow", [3.5, 63.0, 0.5], "{NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    // The draw is timed here but counted in ticks there, so a release that arrives late is a
    // full draw, whose critical hit can kill a cow. A dead cow shows no effect.
    scene_fight::hidden_effect(&instance, "@e[type=cow]", "resistance", -1, 3);
    let arrow = potion_of("slowness");
    hold_with(&instance, &mut ann, HOTBAR + 1, "tipped_arrow", arrow).await;
    shoot(&mut ann, (-90.0, 12.0), 600).await;
    let hit = |s: &[Other]| particles(s, cow) == Some(1) && s.contains(&Other::Damaged(cow));
    let seen = others_until(&mut ann, hit).await;
    assert_eq!(particles(&seen, cow), Some(1), "{seen:#?}");
    assert!(seen.contains(&Other::Damaged(cow)), "{seen:#?}");
    instance.shutdown().await;
}

/// How far a cow walks towards Ann, who holds wheat, in two seconds.
async fn walked(slowed: bool) -> f64 {
    let (instance, mut ann, cow) = ranch(&(scene::line() + &config(None))).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    if slowed {
        let slow = custom("slowness", 3, 1200);
        hold_with(&instance, &mut ann, HOTBAR, "splash_potion", slow).await;
        splash(&instance, &mut ann, |s| particles(s, cow) == Some(1)).await;
    }
    scene::clear(&instance, "Ann");
    scene::teleport(&instance, "@e[type=cow,limit=1]", [9.5, 63.0, 0.5]);
    scene::stack(&instance, "Ann", "wheat");
    let seen = ann.others_in(Duration::from_secs(3)).await.unwrap();
    let nearest = seen
        .iter()
        .filter_map(|o| match o {
            Other::Moved { id, position, .. } if *id == cow => Some(position.0),
            _ => None,
        })
        .fold(9.5, f64::min);
    instance.shutdown().await;
    9.5 - nearest
}

#[tokio::test]
async fn a_slowed_cow_walks_less_far() {
    let (free, slowed) = tokio::join!(walked(false), walked(true));
    assert!(slowed < free * 0.75, "{slowed} {free}");
}

#[tokio::test]
async fn an_effect_on_a_cow_is_still_on_it_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    let config = config(Some(&dir.path().join("world")));
    let (instance, mut ann, cow) = ranch(&(scene::line() + &config)).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    hold(
        &instance,
        &mut ann,
        HOTBAR,
        "splash_potion",
        "long_slowness",
    )
    .await;
    splash(&instance, &mut ann, |s| particles(s, cow) == Some(1)).await;
    instance.shutdown().await;

    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    // What came with the join is gone, so she leaves and comes back to see the cow.
    scene::teleport(&instance, "Ann", [1000.5, 63.0, 0.5]);
    ann.others_in(Duration::from_secs(2)).await.unwrap();
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    let shows = |s: &[Other]| {
        let cows = spawned(s, "cow");
        cows.first().is_some_and(|&c| particles(s, c) == Some(1))
    };
    let seen = next(&mut ann, shows).await;
    let cow = spawned(&seen, "cow")[0];
    assert_eq!(particles(&seen, cow), Some(1), "{seen:#?}");
    instance.shutdown().await;
}
