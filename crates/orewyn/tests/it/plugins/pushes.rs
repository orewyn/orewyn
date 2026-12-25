//! `orewyn:player/push`: a plugin hears every velocity that the server gives a player's own
//! client, whether the client adds it or takes it instead of its own (issue #1097). A launch by
//! a plugin is in [`super::body`].

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Seen, TestClient};

use crate::common;
use crate::fishing::{pool_on, use_rod};
use crate::melee::duel;
use common::building::{joined, providers, world};
use common::clients::{SCOPES, only};
use common::plugins::{self, Dir};
use common::worlds::{join, seen};

/// An instance with the plugin, a stone floor and a world of `mode`.
async fn started(dir: &Dir, mode: &str) -> Instance {
    let config = plugins::config(dir, &world(mode, 0.5, None));
    common::logs::capture();
    Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap()
}

/// What the plugin said of pushes within `time` milliseconds.
async fn said(client: &mut TestClient, time: u64) -> Vec<String> {
    seen(client, time)
        .await
        .into_iter()
        .filter_map(|s| match s {
            Seen::Message(m) if m.starts_with("push ") => Some(m),
            _ => None,
        })
        .collect()
}

/// Ann, joined and standing on the floor, with nothing left to hear.
async fn standing(instance: &Instance) -> TestClient {
    let (mut ann, _) = join(instance, "Ann").await;
    seen(&mut ann, 3000).await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    said(&mut ann, 800).await;
    ann
}

#[tokio::test]
async fn knockback_of_a_hit_replaces_the_velocity() {
    for scope in SCOPES {
        let mut d = duel("test:changes-see", scope).await;
        said(&mut d.bob, 500).await;
        d.ann.attack(d.bob_seen).await.unwrap();
        let got = said(&mut d.bob, 700).await;
        assert!(
            got.iter().any(|l| l.starts_with("push set ")),
            "{scope} {got:?}"
        );
        d.instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_wind_burst_adds_to_the_velocity() {
    // The directory lives as long as the instance, which reloads what changes in it.
    let dir = only("test:changes-see", "");
    let instance = started(&dir, "survival").await;
    let mut ann = standing(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    bob.move_to(1.5, 63.0, 0.5).await.unwrap();
    instance.command("give Ann wind_charge 16");
    seen(&mut ann, 500).await;
    said(&mut bob, 500).await;
    ann.use_item(InteractionHand::MainHand, (0.0, 90.0), 1)
        .await
        .unwrap();
    let got = said(&mut bob, 1500).await;
    assert!(got.iter().any(|l| l.starts_with("push add ")), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_pull_of_a_fishing_rod_adds_to_the_velocity() {
    let dir = only("test:changes-see", "");
    let instance = started(&dir, "survival").await;
    let (instance, mut ann, mut bob) = pool_on(instance).await;
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    said(&mut bob, 500).await;
    use_rod(&mut ann, (-90.0, 0.0), 1).await;
    // The bobber is in flight for a moment before it hangs on Bob.
    said(&mut bob, 1500).await;
    use_rod(&mut ann, (-90.0, 0.0), 2).await;
    let got = said(&mut bob, 1500).await;
    // Ann stands to the west of Bob.
    assert!(got.iter().any(|l| l.starts_with("push add -")), "{got:?}");
    instance.shutdown().await;
}
