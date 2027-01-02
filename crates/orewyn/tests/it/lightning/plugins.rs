//! `orewyn:world/lightning-strike`: a plugin sees a strike, and its cancel leaves no bolt
//! (issue #926) or its bolt harmless (issue #3708).

use std::time::Duration;

use crate::common::clock::{self, count_ticks};
use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, Seen};

use crate::bows::shoot;
use crate::common;
use crate::common::answers::up_to_now;
use crate::enchanted_tools::{ann, equip};
use common::building::{joined, providers, state_of, world};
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
    // The storm strikes where it likes: the trident's bolt would come down on Bob (#3138).
    let on_bob = |o: &Other| matches!(o, Other::Spawned { position, .. } if bolt(o) && (position.0 - 4.5).abs() < 1.0 && (position.2 - 0.5).abs() < 1.0);
    assert!(!seen.iter().any(on_bob), "{seen:?}");
    let got = up_to_now(&instance, &mut ann.client).await;
    let thunder = got.iter().any(
        |s| matches!(s, Seen::PlayedSound { name, .. } if name == "minecraft:item.trident.thunder"),
    );
    assert!(!thunder);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_storm_strike_that_a_plugin_makes_harmless_is_seen_and_lights_no_fire() {
    common::logs::capture();
    let dir = scene::add(only("test:lightning-stop"));
    // A chunk gets a strike in one of 100,000 ticks, so many of them have to tick.
    let far = world("creative", 0.5, None).replace("view-distance = 2", "view-distance = 16");
    let extra = format!("{far}\n[regions]\nsimulation-distance-chunks = 16\n");
    let config = plugins::config(&dir, &extra);
    let providers = providers("stone");
    let instance = Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    scene::difficulty(&instance, "normal");
    scene::gamerule(&instance, "spawn_monsters", false);
    scene::gamerule(&instance, "fire_spread_radius_around_player", -1);
    let mut ann = joined(&instance, "Ann").await;
    scene::weather(&instance, "thunder 20000");

    let deadline = clock::now() + Duration::from_secs(120);
    let got = others_until(&mut ann, |got| {
        got.iter().any(bolt) || clock::now() >= deadline
    })
    .await;
    let (x, y, z) = got
        .iter()
        .find_map(|o| match o {
            Other::Spawned { position, .. } if bolt(o) => Some(*position),
            _ => None,
        })
        .expect("a strike in the storm");
    #[expect(
        clippy::cast_possible_truncation,
        reason = "a block of the loaded chunks"
    )]
    let [x, y, z] = [x, y, z].map(|v| v.floor() as i32);
    // Its fire would come in its first tick, and rain takes 30 ticks to put it out.
    let stats = instance.kernel_stats();
    let end = stats.ticks() + 10;
    others_until(&mut ann, |_| stats.ticks() >= end).await;
    let fire = state_of("fire");
    for (dx, dy, dz) in
        (-1..=1).flat_map(|dx| (-1..=1).flat_map(move |dy| (-1..=1).map(move |dz| (dx, dy, dz))))
    {
        let found = ann.block_at(x + dx, y + dy, z + dz);
        assert!(
            found.is_some(),
            "Ann has no blocks where the bolt came down"
        );
        assert_ne!(found, fire, "fire by the bolt at {x} {y} {z}");
    }
    instance.shutdown().await;
}
