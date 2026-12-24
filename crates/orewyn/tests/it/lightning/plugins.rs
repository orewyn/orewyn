//! `orewyn:world/lightning-strike`: a plugin sees a strike and its cancel leaves no bolt
//! (issue #926).

#![allow(clippy::unwrap_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{ann, equip};
use common::building::{joined, providers, registry_id, world};
use common::clients::only;
use common::plugins;

/// Instance, world and region scope.
const SCOPES: [&str; 3] = ["", "scope = \"world\"", "scope = \"region\""];

/// The directory of the plugins must live as long as the instance.
async fn flat(scope: &str, game_mode: &str) -> (plugins::Dir, Instance) {
    common::logs::capture();
    let dir = only("test:lightning-stop", scope);
    let config = plugins::config(&dir, &world(game_mode, 0.5, None));
    let providers = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers).await;
    (dir, instance.expect("instance starts"))
}

/// Whether a bolt appears for `client` in the next moments.
async fn bolt_appears(client: &mut TestClient) -> bool {
    let bolt = registry_id("entity_type", "lightning_bolt");
    let got = client.others_for(Duration::from_millis(1_000)).await;
    got.unwrap()
        .iter()
        .any(|seen| matches!(seen, Other::Spawned { kind, .. } if *kind == bolt))
}

#[tokio::test]
async fn a_cancelled_strike_leaves_no_bolt() {
    for scope in SCOPES {
        let (_dir, instance) = flat(scope, "creative").await;
        let mut ann = joined(&instance, "Ann").await;
        instance.command("summon lightning_bolt 0.5 63 0.5");
        assert!(
            !bolt_appears(&mut ann).await,
            "cancelled: {scope} {:#?}",
            common::logs::lines()
                .iter()
                .filter(|l| format!("{l:?}").contains("lightning"))
                .collect::<Vec<_>>()
        );
        instance.command("summon lightning_bolt 5.5 63 0.5");
        assert!(bolt_appears(&mut ann).await, "let through: {scope}");
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_cancelled_channeled_strike_has_no_bolt_and_no_thunder() {
    let (_dir, instance) = flat("", "survival").await;
    instance.command("gamerule spawn_monsters false");
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, 36, "trident", (5, 1), 0).await;
    instance.command("weather thunder 1000s");
    ann.wait(7_000).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    assert!(!bolt_appears(&mut bob).await);
    let got = ann.client.seen_for(Duration::from_millis(500)).await;
    let thunder = got.unwrap().iter().any(
        |s| matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:item.trident.thunder"),
    );
    assert!(!thunder);
    instance.shutdown().await;
}
