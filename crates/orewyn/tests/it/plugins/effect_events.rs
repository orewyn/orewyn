//! `orewyn:player/effect-change`: plugins hear a change of a player's status effects, refuse
//! it and change it (issue #961).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Effected, TestClient};

use crate::common;
use common::building::{providers, world};
use common::clients::only;
use common::inventory::Player;
use common::plugins;
use common::worlds::join;

/// Instance, world and region scope.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];

// IDs in vanilla's registries.
const SPEED: i32 = 0;
const POISON: i32 = 18;

/// Ann in a survival world, with only the plugin `id`.
async fn ann_with(id: &str, scope: &str) -> (Instance, TestClient, plugins::Dir) {
    let dir = only(id, scope);
    let config = plugins::config(&dir, &world("survival", 0.5, None));
    common::logs::capture();
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    watch(&mut ann, 300).await;
    (instance, ann, dir)
}

async fn watch(client: &mut TestClient, ms: u64) -> Vec<Effected> {
    client
        .effected_for(Duration::from_millis(ms))
        .await
        .unwrap()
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
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:effects-stop", scope).await;
        instance.command("effect give Ann speed 30");
        let got = watch(&mut ann, 700).await;
        assert_eq!(started(&got, SPEED), None, "{scope}: {got:?}");

        instance.command("effect give Ann poison infinite");
        let got = watch(&mut ann, 700).await;
        assert!(started(&got, POISON).is_some(), "{scope}: {got:?}");
        instance.command("effect clear Ann");
        let got = watch(&mut ann, 700).await;
        assert!(!got.contains(&Effected::Ended(POISON)), "{scope}: {got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_changed_effect_has_the_level_and_time_that_the_plugin_chose() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:effects-change", scope).await;
        instance.command("effect give Ann speed 2");
        let got = watch(&mut ann, 700).await;
        assert_eq!(started(&got, SPEED), Some((2, 80)), "{scope}: {got:?}");
        instance.command("effect give Ann poison infinite");
        let got = watch(&mut ann, 700).await;
        assert_eq!(started(&got, POISON), Some((2, -1)), "{scope}: {got:?}");
        instance.shutdown().await;
    }
}

/// Food and the command raise it, and a removal tells what the player had.
#[tokio::test]
async fn a_plugin_hears_of_effects_that_come_and_go() {
    for scope in SCOPES {
        let (instance, client, _dir) = ann_with("test:effects-see", scope).await;
        let mut ann = Player::new(client);
        instance.command("effect give Ann speed infinite 1");
        let told = ann.wait(700).await;
        let line = "effect add speed 1 -1";
        assert!(told.iter().any(|m| m == line), "{scope}: {told:?}");

        instance.command("effect clear Ann speed");
        let told = ann.wait(700).await;
        assert!(
            told.iter().any(|m| m.starts_with("effect remove speed 1 ")),
            "{scope}: {told:?}"
        );

        instance.command("give Ann golden_apple");
        ann.until(|p| p.own.at(36).is_some()).await;
        let hand = InteractionHand::MainHand;
        ann.client.use_item(hand, (0.0, 0.0), 1).await.unwrap();
        let told = ann.wait(3_000).await;
        let line = "effect add regeneration 1 100";
        assert!(told.iter().any(|m| m == line), "{scope}: {told:?}");
        instance.shutdown().await;
    }
}

/// What waits for the plugins counts as if it had happened.
#[tokio::test]
async fn a_watched_change_is_not_lost_to_another_that_waits() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:effects-see", scope).await;
        instance.command("effect give Ann poison 30");
        instance.command("effect clear Ann");
        watch(&mut ann, 700).await;
        instance.command("effect give Ann speed 2 1");
        watch(&mut ann, 500).await;
        // Weaker and longer: it returns when the stronger one ends.
        instance.command("effect give Ann speed 30");
        let got = watch(&mut ann, 3_000).await;
        let back = got.iter().any(|e| {
            matches!(
                *e,
                Effected::Started {
                    effect: SPEED,
                    amplifier: 0,
                    ..
                }
            )
        });
        assert!(back, "{scope}: {got:?}");
        assert!(
            !got.iter()
                .any(|e| matches!(e, Effected::Started { effect: POISON, .. }))
        );
        instance.shutdown().await;
    }
}
