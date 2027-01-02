//! `orewyn:player/effect-change`: plugins hear a change of a player's status effects, refuse
//! it and change it (issue #961).

use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Effected, TestClient};

use crate::common;
use common::building::{start_plugins, world};
use common::clients::only;
use common::fights::{effects_until, no_effect_for};
use common::inventory::Player;
use common::plugins;
use common::worlds::{join, round_trip};

// IDs in vanilla's registries.
const SPEED: i32 = 0;
const HASTE: i32 = 2;
const POISON: i32 = 18;

/// Ann in a survival world, with only the plugin `id`.
async fn ann_with(id: &str) -> (Instance, TestClient, plugins::Dir) {
    let dir = scene::add(only(id));
    common::logs::capture();
    let instance = start_plugins(&dir, &world("survival", 0.5, None)).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    round_trip(&mut ann, "Ann").await;
    (instance, ann, dir)
}

/// The level and the ticks with which an effect started.
fn started(got: &[Effected], id: i32) -> Option<(i32, i32)> {
    got.iter().find_map(|e| match *e {
        Effected::Started {
            effect,
            amplifier,
            duration,
            ..
        } if effect == id => Some((amplifier, duration)),
        _ => None,
    })
}

#[tokio::test]
async fn a_refused_effect_is_not_given_or_taken() {
    let (instance, mut ann, _dir) = ann_with("test:effects-stop").await;
    scene::effect(&instance, "Ann", "speed", 30, 0);
    scene::effect(&instance, "Ann", "poison", -1, 0);
    let got = effects_until(&mut ann, |got| started(got, POISON).is_some()).await;
    assert!(started(&got, POISON).is_some(), "{got:?}");
    assert_eq!(started(&got, SPEED), None, "{got:?}");
    no_effect_for(&mut ann, 700, |e| {
        matches!(e, Effected::Started { effect: SPEED, .. })
    })
    .await;

    scene::cure(&instance, "Ann", "");
    // What the instance does after the refused removal.
    scene::effect(&instance, "Ann", "haste", 30, 0);
    let got = effects_until(&mut ann, |got| started(got, HASTE).is_some()).await;
    assert!(started(&got, HASTE).is_some(), "{got:?}");
    assert!(!got.contains(&Effected::Ended(POISON)), "{got:?}");
    no_effect_for(&mut ann, 700, |e| *e == Effected::Ended(POISON)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_changed_effect_has_the_level_and_time_that_the_plugin_chose() {
    let (instance, mut ann, _dir) = ann_with("test:effects-change").await;
    scene::effect(&instance, "Ann", "speed", 2, 0);
    let got = effects_until(&mut ann, |got| started(got, SPEED).is_some()).await;
    assert_eq!(started(&got, SPEED), Some((2, 80)), "{got:?}");
    scene::effect(&instance, "Ann", "poison", -1, 0);
    let got = effects_until(&mut ann, |got| started(got, POISON).is_some()).await;
    assert_eq!(started(&got, POISON), Some((2, -1)), "{got:?}");
    instance.shutdown().await;
}

/// Waits until `ann` is told a line that `wanted` picks.
async fn hears(ann: &mut Player, wanted: impl Fn(&str) -> bool) {
    ann.until_said(|_, said| said.iter().any(|m| wanted(m)))
        .await;
}

/// A drink and the command raise it, and a removal tells what the player had.
#[tokio::test]
async fn a_plugin_hears_of_effects_that_come_and_go() {
    let (instance, client, _dir) = ann_with("test:effects-see").await;
    let mut ann = Player::new(client);
    scene::effect(&instance, "Ann", "speed", -1, 1);
    hears(&mut ann, |m| m == "effect add speed 1 -1").await;

    scene::cure(&instance, "Ann", "speed");
    hears(&mut ann, |m| m.starts_with("effect remove speed 1 ")).await;

    let drink = "potion[potion_contents={potion:\"minecraft:regeneration\"}]";
    scene::give(&instance, "Ann", drink, 1);
    ann.until(|p| p.own.at(36).is_some()).await;
    let hand = InteractionHand::MainHand;
    ann.client.use_item(hand, (0.0, 0.0), 1).await.unwrap();
    hears(&mut ann, |m| m == "effect add regeneration 0 900").await;
    instance.shutdown().await;
}

/// Speed started at the level `level`.
fn sped(got: &[Effected], level: i32) -> bool {
    got.iter().any(
        |e| matches!(*e, Effected::Started { effect: SPEED, amplifier, .. } if amplifier == level),
    )
}

/// What waits for the plugins counts as if it had happened.
#[tokio::test]
async fn a_watched_change_is_not_lost_to_another_that_waits() {
    let (instance, client, _dir) = ann_with("test:effects-see").await;
    let mut ann = Player::new(client);
    scene::effect(&instance, "Ann", "poison", 30, 0);
    scene::cure(&instance, "Ann", "");
    hears(&mut ann, |m| m.starts_with("effect remove poison ")).await;
    let mut ann = ann.client;
    scene::effect(&instance, "Ann", "speed", 2, 1);
    effects_until(&mut ann, |got| sped(got, 1)).await;
    // Weaker and longer: it returns when the stronger one ends.
    scene::effect(&instance, "Ann", "speed", 30, 0);
    let got = effects_until(&mut ann, |got| sped(got, 0)).await;
    assert!(sped(&got, 0), "{got:?}");
    let poisoned = |e: &Effected| matches!(e, Effected::Started { effect: POISON, .. });
    assert!(!got.iter().any(poisoned), "{got:?}");
    no_effect_for(&mut ann, 700, poisoned).await;
    instance.shutdown().await;
}
