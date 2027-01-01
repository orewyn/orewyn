//! The advancements that a strike earns (issue #926).

use crate::common::folders::vanilla_advancements;
use crate::common::scene;
use orewyn::instance::Instance;
use orewyn::tools::testclient::TestClient;

use crate::advancements::Told;
use crate::bows::shoot;
use crate::common::building::{joined, world};
use crate::common::sky::darkens;
use crate::common::worlds::until;
use crate::enchanted_tools::{ann, equip};

const PROTECTED: &str = "adventure/lightning_rod_with_villager_no_fire";
const PROTECTED_BY: &str = "lightning_rod_with_villager_no_fire";

async fn flat(fire: i32) -> (tempfile::TempDir, Instance) {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let instance = scene::start(&world("survival", 0.5, Some(&folder)), "stone").await;
    scene::gamerule(&instance, "spawn_monsters", false);
    scene::gamerule(&instance, "fire_spread_radius_around_player", fire);
    (dir, instance)
}

#[tokio::test]
async fn a_villager_spared_by_a_bolt_without_fire_earns_surge_protector() {
    let (_dir, instance) = flat(0).await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 10.5).await.unwrap();
    scene::summon(&instance, "villager", [8.5, 63.0, 0.5], "");
    scene::summon(&instance, "lightning_bolt", [0.5, 63.0, 0.5], "");
    let mut told = Told::default();
    told.hear(&mut ann, PROTECTED, PROTECTED_BY).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_bolt_that_lights_a_fire_earns_no_surge_protector() {
    let (_dir, instance) = flat(-1).await;
    scene::difficulty(&instance, "hard");
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 10.5).await.unwrap();
    scene::summon(&instance, "villager", [8.5, 63.0, 0.5], "");
    scene::summon(&instance, "lightning_bolt", [0.5, 63.0, 0.5], "");
    let mut told = Told::default();
    // The bolt is over within these four seconds of ticks.
    let stats = instance.kernel_stats();
    let end = stats.ticks() + 80;
    let read = async |c: &mut TestClient, time| c.seen_for(time).await;
    told.take(until(&mut ann, read, |_| stats.ticks() >= end).await);
    assert!(!told.has(PROTECTED, PROTECTED_BY));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_channeled_bolt_on_a_villager_earns_very_very_frightening() {
    let (_dir, instance) = flat(0).await;
    let mut ann = ann(&instance).await;
    ann.client.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::summon(&instance, "villager", [4.5, 63.0, 0.5], "");
    // Channeling is number 5 in the enchantment registry; 36 is the first hotbar slot.
    equip(&instance, &mut ann, 36, "trident", (5, 1), 0).await;
    darkens(&instance, &mut ann, true).await;
    shoot(&mut ann.client, (-90.0, 0.0), 700).await;
    let mut told = Told::default();
    let advancement = "adventure/very_very_frightening";
    told.hear(&mut ann.client, advancement, "struck_villager")
        .await;
    instance.shutdown().await;
}
