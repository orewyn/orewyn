//! Status effects: the client sees each one start and end, what it changes, and others see
//! its particles (issue #199).

use crate::common;
use crate::common::fights::{effects_until, no_effect_for};
use crate::common::scene;
use crate::common::scene_fight;
use crate::mobs_hurt::{config, next, ranch};
use common::building::{item, joined, world};
use common::setups::told;
use common::worlds::{join, others_until};
use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Effected, Other, Seen, TestClient};

// IDs in vanilla's registries.
const SPEED: i32 = 0;
const REGENERATION: i32 = 9;
const POISON: i32 = 18;
const HEALTH_BOOST: i32 = 20;
const ABSORPTION: i32 = 21;
const SPEED_COLOR: i32 = 0xff33_ebff_u32.cast_signed();

// twin: `game_rules_player::survivor_on_stone` needs the scene plugin, which this start lacks
async fn ann() -> (Instance, TestClient) {
    let instance = scene::start(&world("survival", 0.5, None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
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

/// Waits until the join is over, so that what it showed counts for nothing later: the answer
/// to a question comes after all that came before it.
async fn settled(client: &mut TestClient) {
    client.request_statistics().await.unwrap();
    told(client, |s| matches!(s, Seen::Statistics(_))).await;
}

#[tokio::test]
async fn an_effect_starts_and_ends_with_its_speed_and_particles() {
    let (instance, mut ann) = ann().await;
    let mut bob = joined(&instance, "Bob").await;
    settled(&mut ann).await;
    settled(&mut bob).await;
    scene::effect(&instance, "Ann", "speed", 2, 1);
    let got = effects_until(&mut ann, |g| {
        started(g, SPEED).is_some() && !modifiers(g).is_empty() && colors(g).is_some()
    })
    .await;
    // Visible with its icon.
    assert_eq!(started(&got, SPEED), Some((1, 40, 6)), "{got:?}");
    assert_eq!(modifiers(&got), [vec![f64::from(0.2_f32) * 2.0]], "{got:?}");
    assert_eq!(colors(&got), Some([SPEED_COLOR].as_slice()), "{got:?}");
    let other = effects_until(&mut bob, |g| colors(g).is_some()).await;
    assert_eq!(colors(&other), Some([SPEED_COLOR].as_slice()), "{other:?}");
    let got = effects_until(&mut ann, |g| {
        g.contains(&Effected::Ended(SPEED)) && !modifiers(g).is_empty() && colors(g).is_some()
    })
    .await;
    assert!(got.contains(&Effected::Ended(SPEED)), "{got:?}");
    assert_eq!(modifiers(&got), [Vec::<f64>::new()], "{got:?}");
    assert_eq!(colors(&got), Some([].as_slice()), "{got:?}");
    // The client counts down itself.
    assert_eq!(started(&got, SPEED), None, "{got:?}");
    no_effect_for(&mut ann, 1_000, |e| match e {
        Effected::Started { effect, .. } => *effect == SPEED,
        Effected::Attribute { .. } => true,
        Effected::Particles { colors, .. } => !colors.is_empty(),
        _ => false,
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn poison_hurts_and_clear_takes_the_effects_away() {
    let (instance, mut ann) = ann().await;
    scene_fight::hidden_effect(&instance, "Ann", "poison", -1, 3);
    let hurt = |g: &[Effected]| health(g).is_some_and(|h| h < 20.0);
    let got = effects_until(&mut ann, |g| started(g, POISON).is_some() && hurt(g)).await;
    // No particles were asked for.
    assert_eq!(started(&got, POISON), Some((3, -1, 4)), "{got:?}");
    assert!(hurt(&got), "{got:?}");
    scene::cure(&instance, "Ann", "poison");
    let ended = Effected::Ended(POISON);
    let got = effects_until(&mut ann, |g| g.contains(&ended)).await;
    assert!(got.contains(&ended), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn health_boost_and_absorption_change_the_hearts() {
    let (instance, mut ann) = ann().await;
    scene::effect(&instance, "Ann", "health_boost", 30, 0);
    scene::effect(&instance, "Ann", "absorption", 30, 1);
    let got = effects_until(&mut ann, |g| {
        started(g, HEALTH_BOOST).is_some()
            && started(g, ABSORPTION).is_some()
            && g.contains(&Effected::Absorption(8.0))
    })
    .await;
    assert!(started(&got, HEALTH_BOOST).is_some(), "{got:?}");
    assert!(started(&got, ABSORPTION).is_some(), "{got:?}");
    assert!(got.contains(&Effected::Absorption(8.0)), "{got:?}");
    scene::cure(&instance, "Ann", "");
    let got = effects_until(&mut ann, |g| {
        g.contains(&Effected::Ended(HEALTH_BOOST)) && g.contains(&Effected::Absorption(0.0))
    })
    .await;
    assert!(got.contains(&Effected::Ended(HEALTH_BOOST)), "{got:?}");
    assert!(got.contains(&Effected::Absorption(0.0)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_player_who_returns_has_its_effects_still() {
    let dir = tempfile::tempdir().unwrap();
    let instance = scene::start(&world("survival", 0.5, Some(dir.path())), "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    scene::effect(&instance, "Ann", "speed", -1, 0);
    effects_until(&mut ann, |g| started(g, SPEED).is_some()).await;
    drop(ann);
    let left = |o: &Other| matches!(o, Other::Unlisted(_));
    others_until(&mut bob, |got| got.iter().any(left)).await;
    // Not `joined`, which drops what comes with the first chunks.
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = effects_until(&mut ann, |g| started(g, SPEED).is_some()).await;
    assert_eq!(started(&got, SPEED), Some((0, -1, 6)), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn death_ends_the_effects() {
    let (instance, mut ann) = ann().await;
    scene::effect(&instance, "Ann", "speed", -1, 0);
    effects_until(&mut ann, |g| colors(g) == Some([SPEED_COLOR].as_slice())).await;
    scene::effect(&instance, "Ann", "instant_damage", 1, 5);
    let got = effects_until(&mut ann, |g| {
        g.contains(&Effected::Ended(SPEED)) && colors(g) == Some([].as_slice())
    })
    .await;
    assert!(got.contains(&Effected::Ended(SPEED)), "{got:?}");
    assert_eq!(colors(&got), Some([].as_slice()), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_golden_apple_gives_its_effects_and_they_show() {
    let (instance, mut ann) = ann().await;
    scene::stack(&instance, "Ann", "golden_apple");
    let apple = item("golden_apple");
    told(
        &mut ann,
        |s| matches!(s, Seen::Screen(s) if s.window == 0 && s.total(apple) > 0),
    )
    .await;
    ann.use_item(InteractionHand::MainHand, (0.0, 0.0), 1)
        .await
        .unwrap();
    let got = effects_until(&mut ann, |g| {
        started(g, REGENERATION).is_some() && g.contains(&Effected::Absorption(4.0))
    })
    .await;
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
    let (instance, mut ann, cow) = ranch(&(scene::line() + &config(None))).await;
    let flags = |seen: &[Other], wanted: i8| {
        let value = described(seen, cow, FLAGS);
        matches!(value, Some(EntityDataValue::Byte { value }) if *value & INVISIBLE == wanted)
    };

    scene::effect(&instance, "@e[type=cow]", "invisibility", -1, 0);
    next(&mut ann, |s| flags(s, INVISIBLE)).await;
    scene::cure(&instance, "@e[type=cow]", "");
    next(&mut ann, |s| flags(s, 0)).await;

    scene::effect(&instance, "@e[type=cow]", "instant_damage", 1, 0);
    next(&mut ann, |s| {
        matches!(described(s, cow, HEALTH), Some(EntityDataValue::Float { value }) if *value < 10.0)
    })
    .await;
    scene::effect(&instance, "@e[type=cow]", "instant_damage", 1, 10);
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&cow));
    next(&mut ann, |s| s.iter().any(gone)).await;
    instance.shutdown().await;
}
