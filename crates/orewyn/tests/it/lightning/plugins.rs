//! `orewyn:world/lightning-strike`: a plugin sees a strike and its cancel leaves no bolt
//! (issue #926).

use crate::common::clock::count_ticks;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen};

use crate::bows::shoot;
use crate::common;
use crate::common::answers::up_to_now;
use crate::common::scene;
use crate::enchanted_tools::{ann, equip};
use common::building::{joined, providers, world};
use common::clients::only;
use common::mobs::spawned;
use common::plugins;
use common::sky::darkens;
use common::worlds::{no_others_for, others_until};

/// The directory of the plugins must live as long as the instance.
async fn flat(game_mode: &str) -> (plugins::Dir, Instance) {
    common::logs::capture();
    let dir = scene::add(only("test:lightning-stop"));
    let config = plugins::config(&dir, &world(game_mode, 0.5, None));
    let providers = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks);
    (dir, instance.expect("instance starts"))
}

fn bolt(o: &Other) -> bool {
    spawned(std::slice::from_ref(o), "lightning_bolt") > 0
}

#[tokio::test]
async fn a_cancelled_strike_leaves_no_bolt() {
    let (_dir, instance) = flat("creative").await;
    let mut ann = joined(&instance, "Ann").await;
    scene::summon(&instance, "lightning_bolt", [0.5, 63.0, 0.5], "");
    scene::summon(&instance, "lightning_bolt", [5.5, 63.0, 0.5], "");
    // The second is let through, and comes after the first would have.
    let got = others_until(&mut ann, |got| got.iter().any(bolt)).await;
    let came: Vec<f64> = got
        .iter()
        .filter_map(|o| match o {
            Other::Spawned { position, .. } if bolt(o) => Some(position.0),
            _ => None,
        })
        .collect();
    assert_eq!(
        came,
        [5.5],
        "only the one that was let through: {:#?}",
        common::logs::lines()
            .iter()
            .filter(|l| format!("{l:?}").contains("lightning"))
            .collect::<Vec<_>>()
    );
    no_others_for(&mut ann, 1_000, bolt).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cancelled_channeled_strike_has_no_bolt_and_no_thunder() {
    let (_dir, instance) = flat("").await;
    scene::gamerule(&instance, "spawn_monsters", false);
    let mut ann = ann(&instance).await;
    let mut bob = joined(&instance, "Bob").await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(4.5, 63.0, 0.5).await.unwrap();
    equip(&instance, &mut ann, 36, "trident", (5, 1), 0).await;
    darkens(&instance, &mut ann, true).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    // The trident is at Bob and back within these ticks.
    let stats = instance.kernel_stats();
    let end = stats.ticks() + 30;
    let seen = others_until(&mut bob, |_| stats.ticks() >= end).await;
    assert!(!seen.iter().any(bolt), "{seen:?}");
    let got = up_to_now(&instance, &mut ann.client).await;
    let thunder = got.iter().any(
        |s| matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:item.trident.thunder"),
    );
    assert!(!thunder);
    instance.shutdown().await;
}
