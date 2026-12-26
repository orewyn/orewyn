//! The mob of a plugin with a body: a sword, an arrow, fire and a potion hurt it, it dies
//! and drops, a lead holds it, a player rides it, the plugin hears and changes each, and it
//! is the same after its chunk unloads and after a restart.

#![allow(clippy::unwrap_used, clippy::expect_used, reason = "tests fail loudly")]

use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::mobs_hurt::{next, spawned};
use crate::potions::{hold, throw};
use common::building::{HOTBAR, joined, providers, world};
use common::{logs, plugins};

/// The metadata index of the health of a living entity.
const HEALTH: u8 = 9;
const EAST: f32 = -90.0;
/// The equipment slot of the head.
const HEAD: u8 = 5;

async fn start(dir: &plugins::Dir, config: &str) -> (Instance, TestClient) {
    let config = plugins::config(dir, config);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .unwrap();
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

fn config(world_dir: Option<&std::path::Path>) -> String {
    world("survival", 0.5, world_dir)
        .replace(
            "generator",
            "physics = \"vanilla:physics\"\nmobs = \"vanilla:mobs\"\ngenerator",
        )
        .replace(
            "view-distance = 2\n",
            "view-distance = 2\nunload-delay = 10\n",
        )
}

async fn herd(instance: &Instance, ann: &mut TestClient, which: &str) -> i32 {
    instance.command(&format!("herd {which}"));
    let seen = next(ann, |s| !spawned(s, "cow").is_empty()).await;
    spawned(&seen, "cow")[0]
}

async fn wait(ann: &mut TestClient, ms: u64) -> Vec<Other> {
    ann.others_for(Duration::from_millis(ms)).await.unwrap()
}

fn health(seen: &[Other], of: i32) -> Option<f32> {
    let values = seen.iter().filter_map(|o| match o {
        Other::Described { id, values } if *id == of => Some(values),
        _ => None,
    });
    let mut health = values.flatten().filter_map(|(index, value)| match value {
        EntityDataValue::Float { value } if *index == HEALTH => Some(*value),
        _ => None,
    });
    health.next_back()
}

/// Whether the mob shows something on its head.
fn helmeted(seen: &[Other], of: i32) -> bool {
    seen.iter().any(|o| {
        matches!(o, Other::Equipped { id, slots } if *id == of
            && slots.iter().any(|(slot, item)| *slot == HEAD && item.is_some()))
    })
}

fn carries(seen: &[Other], of: i32) -> bool {
    seen.iter().any(|o| {
        matches!(o, Other::Passengers { vehicle, riders } if *vehicle == of && !riders.is_empty())
    })
}

fn led(seen: &[Other], mob: i32) -> bool {
    seen.iter()
        .any(|o| matches!(o, Other::Linked { source, dest } if *source == mob && *dest != 0))
}

#[tokio::test]
async fn weapons_fire_and_potions_hurt_it_and_it_dies_and_drops() {
    logs::capture();
    let dir = plugins::package_of("orewyn_test_mob_body");
    let (instance, mut ann) = start(&dir, &config(None)).await;
    let cow = herd(&instance, &mut ann, "strong").await;
    instance.command("give Ann iron_sword");
    wait(&mut ann, 900).await;
    ann.attack(cow).await.unwrap();
    let seen = wait(&mut ann, 1000).await;
    // The plugin made 3 of the 6 of the sword.
    assert_eq!(health(&seen, cow), Some(97.0), "{seen:?}");

    instance.command("clear Ann");
    instance.command("give Ann bow");
    instance.command("give Ann arrow");
    wait(&mut ann, 500).await;
    shoot(&mut ann, (EAST, 15.0), 1300).await;
    wait(&mut ann, 1000).await;
    assert!(
        logs::has_line(&["blow 1 minecraft:arrow"]),
        "{:?}",
        logs::lines()
    );

    // The sword knocked it back.
    instance.command("tp @e[type=cow,limit=1] 2.5 63 0.5");
    instance.command("setblock 2 63 0 fire");
    wait(&mut ann, 2000).await;
    instance.command("setblock 2 63 0 air");
    assert!(
        logs::has_line(&["blow 1 minecraft:in_fire"]),
        "{:?}",
        logs::lines()
    );

    instance.command("tp @e[type=cow,limit=1] 2.5 63 0.5");
    instance.command("clear Ann");
    hold(&instance, &mut ann, HOTBAR, "splash_potion", "harming").await;
    throw(&mut ann, (0.0, 90.0)).await;
    wait(&mut ann, 2000).await;
    assert!(
        logs::has_line(&["blow 1 minecraft:indirect_magic"]),
        "{:?}",
        logs::lines()
    );

    instance.command("clear Ann");
    let weak = herd(&instance, &mut ann, "weak").await;
    instance.command("give Ann iron_sword");
    wait(&mut ann, 900).await;
    ann.attack(weak).await.unwrap();
    let seen = wait(&mut ann, 3000).await;
    let lines = logs::lines();
    let death = lines.iter().find(|l| l.contains("death 3"));
    assert!(
        death.is_some_and(|l| l.contains("minecraft:beef")),
        "{lines:?}"
    );
    let gone = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&weak));
    assert!(seen.iter().any(gone), "{seen:?}");
    // She walks over each of the drops.
    for _ in 0..3 {
        instance.command("tp Ann @e[type=item,limit=1]");
        wait(&mut ann, 1000).await;
    }
    instance.command("clear Ann diamond 0");
    wait(&mut ann, 500).await;
    assert!(logs::has_line(&[
        "minecraft.command.name=\"clear\"",
        "Found 1"
    ]));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lead_holds_it_and_a_player_rides_it_unless_the_plugin_says_no() {
    logs::capture();
    let dir = plugins::package_of("orewyn_test_mob_body");
    let (instance, mut ann) = start(&dir, &config(None)).await;
    let cow = herd(&instance, &mut ann, "strong").await;
    let stubborn = herd(&instance, &mut ann, "stubborn").await;
    let shy = herd(&instance, &mut ann, "shy").await;
    let hand = InteractionHand::MainHand;

    ann.use_entity(shy, hand).await.unwrap();
    let seen = wait(&mut ann, 1000).await;
    assert!(!carries(&seen, shy), "{seen:?}");
    ann.use_entity(cow, hand).await.unwrap();
    let seen = wait(&mut ann, 1000).await;
    assert!(carries(&seen, cow), "{seen:?}");
    assert!(
        logs::has_line(&["mounted minecraft:cow"]),
        "{:?}",
        logs::lines()
    );
    ann.sneak(true).await.unwrap();
    wait(&mut ann, 500).await;
    ann.sneak(false).await.unwrap();

    instance.command("give Ann lead 2");
    instance.command("tp Ann 0.5 63 0.5");
    wait(&mut ann, 500).await;
    ann.use_entity(stubborn, hand).await.unwrap();
    let seen = wait(&mut ann, 1000).await;
    assert!(logs::has_line(&["leash 2"]), "{:?}", logs::lines());
    assert!(!led(&seen, stubborn), "{seen:?}");
    ann.use_entity(cow, hand).await.unwrap();
    let seen = wait(&mut ann, 1000).await;
    assert!(led(&seen, cow), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn its_body_is_the_same_after_its_chunk_unloads_and_after_a_restart() {
    let dir = plugins::package_of("orewyn_test_mob_body");
    let world_dir = tempfile::tempdir().unwrap();
    let config = config(Some(&world_dir.path().join("world")));
    let (instance, mut ann) = start(&dir, &config).await;
    let cow = herd(&instance, &mut ann, "strong").await;
    instance.command("give Ann iron_sword");
    wait(&mut ann, 900).await;
    ann.attack(cow).await.unwrap();
    let seen = wait(&mut ann, 1000).await;
    assert_eq!(health(&seen, cow), Some(97.0), "{seen:?}");
    instance.command("herd guard");
    let seen = next(&mut ann, |s| !spawned(s, "skeleton").is_empty()).await;
    let guard = spawned(&seen, "skeleton")[0];
    instance.command(
        "setblock 3 63 3 dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:iron_helmet\",count:1}]}",
    );
    instance.command("setblock 3 63 2 redstone_block");
    next(&mut ann, |s| helmeted(s, guard)).await;

    instance.command("tp Ann 1000 63 0");
    wait(&mut ann, 2000).await;
    instance.command("tp Ann 0.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let back = spawned(&seen, "cow")[0];
    instance.command("tp Ann @e[type=cow,limit=1]");
    wait(&mut ann, 900).await;
    ann.attack(back).await.unwrap();
    let seen = wait(&mut ann, 1000).await;
    assert_eq!(health(&seen, back), Some(94.0), "{seen:?}");
    instance.shutdown().await;

    let (instance, mut ann) = start(&dir, &config).await;
    instance.command("tp Ann 1000 63 0");
    wait(&mut ann, 2000).await;
    instance.command("tp Ann 0.5 63 0.5");
    let seen = next(&mut ann, |s| {
        !spawned(s, "cow").is_empty()
            && spawned(s, "skeleton")
                .first()
                .is_some_and(|&g| helmeted(s, g))
    })
    .await;
    let again = spawned(&seen, "cow")[0];
    instance.command("tp Ann @e[type=cow,limit=1]");
    wait(&mut ann, 900).await;
    ann.attack(again).await.unwrap();
    let seen = wait(&mut ann, 1000).await;
    assert_eq!(health(&seen, again), Some(91.0), "{seen:?}");
    instance.shutdown().await;
}
