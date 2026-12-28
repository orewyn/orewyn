//! `orewyn:world/entity-damage` and `entity-death`: a plugin hears of the blows that animals
//! take and of their deaths, and changes or cancels them.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use crate::mobs_hurt::{config, next, spawned};
use crate::potions::mobs::particles;
use common::building::{joined, providers};
use common::{logs, plugins};

/// The metadata index of the health of a living entity.
const HEALTH: u8 = 9;

async fn ranch() -> (plugins::Dir, Instance, TestClient) {
    logs::capture();
    let dir = plugins::package_of("orewyn_test_mob_events");
    let config = plugins::config(&dir, &config(None));
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let ann = joined(&instance, "Ann").await;
    instance.command("give Ann iron_sword");
    (dir, instance, ann)
}

async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str, nbt: &str) -> i32 {
    instance.command(&format!("summon {kind} 1.5 63 0.5 {nbt}"));
    let seen = next(ann, |s| !spawned(s, kind).is_empty()).await;
    spawned(&seen, kind)[0]
}

/// Swings once and returns what is seen in the second after.
async fn hit(instance: &Instance, ann: &mut TestClient, kind: &str, id: i32) -> Vec<Other> {
    // The cooldown of the sword and the invulnerability pass.
    ann.others_for(Duration::from_millis(900)).await.unwrap();
    instance.command(&format!("tp Ann @e[type={kind},limit=1]"));
    ann.others_for(Duration::from_millis(200)).await.unwrap();
    ann.attack(id).await.unwrap();
    ann.others_for(Duration::from_secs(1)).await.unwrap()
}

fn health(seen: &[Other], of: i32) -> Vec<f32> {
    let values = seen.iter().filter_map(|o| match o {
        Other::Described { id, values } if *id == of => Some(values),
        _ => None,
    });
    let health = values.flatten().filter_map(|(index, value)| match value {
        EntityDataValue::Float { value } if *index == HEALTH => Some(*value),
        _ => None,
    });
    health.collect()
}

#[tokio::test]
async fn a_plugin_lowers_and_cancels_blows_on_animals() {
    let (_dir, instance, mut ann) = ranch().await;
    let cow = summon(&instance, &mut ann, "cow", "").await;
    let seen = hit(&instance, &mut ann, "cow", cow).await;
    assert!(logs::has_line(&["hit cow minecraft:player_attack 6 true"]));
    assert_eq!(health(&seen, cow), [9.0], "{seen:?}");
    let pig = summon(&instance, &mut ann, "pig", "").await;
    let seen = hit(&instance, &mut ann, "pig", pig).await;
    assert!(logs::has_line(&["hit pig"]));
    assert!(!seen.contains(&Other::Damaged(pig)), "{seen:?}");
}

#[tokio::test]
async fn a_plugin_reads_and_changes_what_a_death_leaves() {
    let (_dir, instance, mut ann) = ranch().await;
    let chicken = summon(&instance, &mut ann, "chicken", "").await;
    instance.command("tp Ann @e[type=chicken,limit=1]");
    ann.others_for(Duration::from_millis(900)).await.unwrap();
    instance.command("tp Ann @e[type=chicken,limit=1]");
    ann.others_for(Duration::from_millis(200)).await.unwrap();
    ann.attack(chicken).await.unwrap();
    // The orbs and the items fall where she stands.
    let got = ann.seen_for(Duration::from_secs(3)).await.unwrap();
    let seven = |s: &Seen| matches!(s, Seen::Experience { total: 7, .. });
    assert!(got.iter().any(seven), "{got:?}");
    let lines = logs::lines();
    let death = lines.iter().find(|l| l.contains("death chicken"));
    assert!(
        death.is_some_and(|l| l.contains("minecraft:chicken") && l.contains("true")),
        "{lines:?}"
    );
    instance.command("clear Ann diamond 0");
    ann.seen_for(Duration::from_secs(1)).await.unwrap();
    let lines = logs::lines();
    assert!(
        logs::has_line(&["minecraft.command.name=\"clear\"", "Found 1"]),
        "{lines:?}"
    );
}

#[tokio::test]
async fn a_plugin_cancels_a_death() {
    let (_dir, instance, mut ann) = ranch().await;
    let sheep = summon(&instance, &mut ann, "sheep", "").await;
    hit(&instance, &mut ann, "sheep", sheep).await;
    let seen = hit(&instance, &mut ann, "sheep", sheep).await;
    assert!(logs::has_line(&["death sheep"]));
    assert_eq!(health(&seen, sheep).last(), Some(&8.0), "{seen:?}");
}

#[tokio::test]
async fn a_cancelled_arrow_gives_an_animal_no_effects() {
    let (_dir, instance, mut ann) = ranch().await;
    // Cows take the arrow, pigs do not: the plugin cancels their damage.
    // The plugin lowers `/kill` to one point too, so the cow stays: each has its own line.
    let cow = dispensed_at(&instance, &mut ann, "cow", 0).await;
    assert_eq!(particles(&cow.1, cow.0), Some(1), "{:?}", cow.1);
    let pig = dispensed_at(&instance, &mut ann, "pig", -3).await;
    assert!(logs::has_line(&["hit pig minecraft:arrow"]));
    assert_eq!(particles(&pig.1, pig.0), None, "{:?}", pig.1);
    instance.shutdown().await;
}

/// Shoots an arrow of slowness out of a dispenser at a new animal that stands still, along
/// the row of blocks at `z`.
async fn dispensed_at(
    instance: &Instance,
    ann: &mut TestClient,
    kind: &str,
    z: i32,
) -> (i32, Vec<Other>) {
    let middle = f64::from(z) + 0.5;
    // Out of the line: beside the animal she pushes it away, and the arrow hits her.
    instance.command(&format!("tp Ann 1.5 63 {}", middle + 4.0));
    instance.command(&format!("summon {kind} 1.5 63 {middle} {{NoAI:1b}}"));
    let seen = next(ann, |s| !spawned(s, kind).is_empty()).await;
    let id = spawned(&seen, kind)[0];
    instance.command(&format!(
        "setblock 4 63 {z} dispenser[facing=west]{{Items:[{{Slot:0b,count:1,\
         id:\"minecraft:tipped_arrow\",\
         components:{{\"minecraft:potion_contents\":{{potion:\"minecraft:slowness\"}}}}}}]}}"
    ));
    ann.others_for(Duration::from_millis(300)).await.unwrap();
    instance.command(&format!("setblock 5 63 {z} redstone_block"));
    let seen = ann.others_for(Duration::from_secs(1)).await.unwrap();
    (id, seen)
}
