//! `orewyn:world/lightning-strike`: a plugin sees a strike and its cancel leaves no bolt
//! (issue #926).

use crate::common::clock::InGame;
use crate::common::clock::count_ticks;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::enchanted_tools::{ann, equip};
use common::building::{joined, providers, world};
use common::clients::only;
use common::mobs::spawned;
use common::plugins;

/// The directory of the plugins must live as long as the instance.
async fn flat(game_mode: &str) -> (plugins::Dir, Instance) {
    common::logs::capture();
    let dir = only("test:lightning-stop");
    let config = plugins::config(&dir, &world(game_mode, 0.5, None));
    let providers = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks);
    (dir, instance.expect("instance starts"))
}

/// The bolts that appear for `client` in the next moments, with where each one is.
async fn bolts(client: &mut TestClient) -> Vec<Other> {
    let mut got = client
        .others_in(Duration::from_millis(1_000))
        .await
        .unwrap();
    got.retain(|o| spawned(std::slice::from_ref(o), "lightning_bolt") > 0);
    got
}

#[tokio::test]
async fn a_cancelled_strike_leaves_no_bolt() {
    let (_dir, instance) = flat("creative").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command("summon lightning_bolt 0.5 63 0.5");
    assert!(
        bolts(&mut ann).await.is_empty(),
        "cancelled: {:#?}",
        common::logs::lines()
            .iter()
            .filter(|l| format!("{l:?}").contains("lightning"))
            .collect::<Vec<_>>()
    );
    instance.command("summon lightning_bolt 5.5 63 0.5");
    assert!(!bolts(&mut ann).await.is_empty(), "let through");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_channeled_strike_has_no_bolt_and_no_thunder() {
    let (_dir, instance) = flat("").await;
    instance.command("gamerule spawn_monsters false");
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, 36, "trident", (5, 1), 0).await;
    instance.command("weather thunder 1000s");
    ann.wait(7_000).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let seen = bolts(&mut bob).await;
    assert!(seen.is_empty(), "{seen:?}");
    let got = ann.client.seen_in(Duration::from_millis(500)).await;
    let thunder = got.unwrap().iter().any(
        |s| matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:item.trident.thunder"),
    );
    assert!(!thunder);
    instance.shutdown().await;
}
