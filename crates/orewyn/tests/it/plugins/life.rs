//! `orewyn:player/death` and `respawn`: a plugin keeps a player alive, keeps what the dead
//! carry, holds them on the death screen or brings them back in another world (issue #960).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, Seen, TestClient};

use crate::common;
use common::building::{item, joined, start, world};
use common::clients::only;
use common::plugins::{self, Dir};
use common::portals;
use common::worlds::seen;

/// Instance, world and region scope.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];
/// Instant damage far past full health.
const KILL: &str = "effect give Ann instant_damage 1 10";
const BACK: (f64, f64, f64) = (0.5, 63.0, 0.5);

/// Ann with five diamonds, in survival, with only `id` turned on.
async fn ann_with(id: &str, scope: &str) -> (Instance, TestClient, Dir) {
    let dir = only(id, scope);
    let config = plugins::config(&dir, &world("survival", 0.5, None));
    common::logs::capture();
    let providers = common::building::providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap();
    let ann = with_diamonds(&instance).await;
    (instance, ann, dir)
}

async fn with_diamonds(instance: &Instance) -> TestClient {
    let mut ann = joined(instance, "Ann").await;
    instance.command("give Ann diamond 5");
    seen(&mut ann, 500).await;
    ann
}

async fn fought(client: &mut TestClient) -> Vec<Fought> {
    client
        .fought_for(Duration::from_millis(1_500))
        .await
        .unwrap()
}

fn died(got: &[Fought]) -> bool {
    got.iter().any(|f| matches!(f, Fought::Died(_)))
}

fn respawned(got: &[Seen]) -> Option<(&str, (f64, f64, f64))> {
    got.iter().find_map(|s| match s {
        Seen::Respawn {
            dimension,
            position,
            ..
        } => Some((dimension.as_str(), *position)),
        _ => None,
    })
}

fn diamonds(got: &[Seen]) -> Option<i32> {
    got.iter().rev().find_map(|s| match s {
        Seen::Screen(s) if s.window == 0 => Some(s.total(item("diamond"))),
        _ => None,
    })
}

#[tokio::test]
async fn a_cancelled_death_leaves_the_player_alive_with_full_health() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:death-stop", scope).await;
        instance.command(KILL);
        let got = fought(&mut ann).await;
        assert!(got.contains(&Fought::Health(20.0)), "{scope} {got:?}");
        assert!(!got.contains(&Fought::Health(0.0)), "{scope} {got:?}");
        assert!(!died(&got), "{scope} {got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_keeps_the_inventory_of_the_dead() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:death-keep", scope).await;
        instance.command(KILL);
        let got = seen(&mut ann, 1_500).await;
        let told = Seen::Message("died of minecraft:magic, by another: false".into());
        assert!(got.contains(&told), "{scope} {got:?}");
        ann.respawn().await.unwrap();
        let got = seen(&mut ann, 1_500).await;
        assert_eq!(respawned(&got).map(|r| r.1), Some(BACK), "{scope} {got:?}");
        assert_eq!(diamonds(&got), Some(5), "{scope} {got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_cancelled_respawn_shows_the_death_screen_again() {
    for scope in SCOPES {
        let (instance, mut ann, _dir) = ann_with("test:respawn-stop", scope).await;
        instance.command(KILL);
        assert!(died(&fought(&mut ann).await), "{scope}");
        ann.respawn().await.unwrap();
        let got = fought(&mut ann).await;
        assert!(
            got.contains(&Fought::Died(String::new())),
            "{scope} {got:?}"
        );
        ann.respawn().await.unwrap();
        let got = seen(&mut ann, 1_500).await;
        assert_eq!(respawned(&got).map(|r| r.1), Some(BACK), "{scope} {got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_plugin_brings_the_dead_back_in_another_world() {
    for scope in SCOPES {
        let save = tempfile::tempdir().unwrap();
        let dir = only("test:respawn-send", scope);
        let worlds = portals::worlds(&save.path().join("world"), "survival");
        let instance = portals::start(&plugins::config(&dir, &worlds)).await;
        let mut ann = with_diamonds(&instance).await;
        instance.command(KILL);
        assert!(died(&fought(&mut ann).await), "{scope}");
        ann.respawn().await.unwrap();
        let got = seen(&mut ann, 3_000).await;
        assert_eq!(
            respawned(&got),
            Some(("orewyn:end", (0.5, 127.0, 0.5))),
            "{scope} {got:?}"
        );
        let told = Seen::Message("asked for orewyn:world".into());
        assert!(got.contains(&told), "{scope} {got:?}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn without_a_plugin_on_them_death_and_respawn_stay_as_they_are() {
    let instance = start(&world("survival", 0.5, None), "stone").await;
    let mut ann = with_diamonds(&instance).await;
    instance.command(KILL);
    let got = fought(&mut ann).await;
    assert!(got.contains(&Fought::Health(0.0)), "{got:?}");
    assert!(died(&got), "{got:?}");
    instance.shutdown().await;
}
