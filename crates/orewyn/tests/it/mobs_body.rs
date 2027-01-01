//! The mob of a plugin with a body: a sword, an arrow, fire and a potion hurt it, it dies
//! and drops, a lead holds it, a player rides it, the plugin hears and changes each, and it
//! is the same after its chunk unloads and after a restart.

use crate::common::clock::{InGame, hurry, ticks_pass};
use crate::common::mobs::health_of;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, TestClient};

use crate::bows::shoot;
use crate::common;
use crate::mobs_hurt::{next, spawned};
use crate::potions::{hold, throw};
use common::building::{HOTBAR, joined, start_plugins, with_mobs, world};
use common::mobs::{finds_the_diamond, logged, removed};
use common::{logs, plugins};

const EAST: f32 = -90.0;
const HEAD: u8 = 5;
const COW: &str = "@e[type=cow,limit=1]";

async fn start(dir: &plugins::Dir, config: &str) -> (Instance, TestClient) {
    let instance = start_plugins(dir, config).await;
    let ann = joined(&instance, "Ann").await;
    (instance, ann)
}

fn config(world_dir: Option<&std::path::Path>) -> String {
    with_mobs(&world("survival", 0.5, world_dir)).replace(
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
    ann.others_in(Duration::from_millis(ms)).await.unwrap()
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
    hurry();
    logs::capture();
    let dir = scene::add(plugins::package_of("orewyn_test_mob_body"));
    let (instance, mut ann) = start(&dir, &config(None)).await;
    let cow = herd(&instance, &mut ann, "strong").await;
    scene::give(&instance, "Ann", "iron_sword", 1);
    wait(&mut ann, 900).await;
    ann.attack(cow).await.unwrap();
    let seen = next(&mut ann, |s| health_of(s, cow).is_some_and(|h| h < 100.0)).await;
    // The plugin made 3 of the 6 of the sword.
    assert_eq!(health_of(&seen, cow), Some(97.0), "{seen:?}");

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "bow", 1);
    scene::give(&instance, "Ann", "arrow", 1);
    wait(&mut ann, 500).await;
    shoot(&mut ann, (EAST, 15.0), 1300).await;
    logged(&mut ann, &["blow 1 minecraft:arrow"]).await;
    assert!(
        logs::has_line(&["blow 1 minecraft:arrow"]),
        "{:?}",
        logs::lines()
    );

    // The sword knocked it back.
    scene::teleport(&instance, COW, [2.5, 63.0, 0.5]);
    scene::block(&instance, [2, 63, 0], "fire");
    logged(&mut ann, &["blow 1 minecraft:in_fire"]).await;
    scene::block(&instance, [2, 63, 0], "air");
    assert!(
        logs::has_line(&["blow 1 minecraft:in_fire"]),
        "{:?}",
        logs::lines()
    );

    scene::teleport(&instance, COW, [2.5, 63.0, 0.5]);
    scene::clear(&instance, "Ann");
    // A scene takes effect after its tick: it must not take what she holds next.
    ticks_pass(&instance, 2).await;
    hold(&instance, &mut ann, HOTBAR, "splash_potion", "harming").await;
    throw(&mut ann, (0.0, 90.0)).await;
    logged(&mut ann, &["blow 1 minecraft:indirect_magic"]).await;
    assert!(
        logs::has_line(&["blow 1 minecraft:indirect_magic"]),
        "{:?}",
        logs::lines()
    );

    scene::clear(&instance, "Ann");
    let weak = herd(&instance, &mut ann, "weak").await;
    scene::give(&instance, "Ann", "iron_sword", 1);
    wait(&mut ann, 900).await;
    ann.attack(weak).await.unwrap();
    let dead = |s: &[Other]| removed(s, weak) && logs::has_line(&["death 3"]);
    let seen = next(&mut ann, dead).await;
    let lines = logs::lines();
    let death = lines.iter().find(|l| l.contains("death 3"));
    assert!(
        death.is_some_and(|l| l.contains("minecraft:beef")),
        "{lines:?}"
    );
    assert!(removed(&seen, weak), "{seen:?}");
    // She walks over the drops.
    finds_the_diamond(&instance, &mut ann).await;
    assert!(logs::has_line(&["Removed 1 item(s)"]));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_lead_holds_it_and_a_player_rides_it_unless_the_plugin_says_no() {
    logs::capture();
    let dir = scene::add(plugins::package_of("orewyn_test_mob_body"));
    let (instance, mut ann) = start(&dir, &config(None)).await;
    let cow = herd(&instance, &mut ann, "strong").await;
    let stubborn = herd(&instance, &mut ann, "stubborn").await;
    let shy = herd(&instance, &mut ann, "shy").await;
    let hand = InteractionHand::MainHand;

    ann.use_entity(shy, hand).await.unwrap();
    ann.use_entity(cow, hand).await.unwrap();
    // The later use carries her, so the one of the shy cow was handled before.
    let up = |s: &[Other]| carries(s, cow) && logs::has_line(&["mounted minecraft:cow"]);
    let seen = next(&mut ann, up).await;
    assert!(!carries(&seen, shy), "{seen:?}");
    assert!(carries(&seen, cow), "{seen:?}");
    assert!(
        logs::has_line(&["mounted minecraft:cow"]),
        "{:?}",
        logs::lines()
    );
    ann.sneak(true).await.unwrap();
    wait(&mut ann, 500).await;
    ann.sneak(false).await.unwrap();

    scene::give(&instance, "Ann", "lead", 2);
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    wait(&mut ann, 500).await;
    ann.use_entity(stubborn, hand).await.unwrap();
    ann.use_entity(cow, hand).await.unwrap();
    // The later use leads the cow, so the one of the stubborn cow was handled before.
    let seen = next(&mut ann, |s| led(s, cow) && logs::has_line(&["leash 2"])).await;
    assert!(logs::has_line(&["leash 2"]), "{:?}", logs::lines());
    assert!(!led(&seen, stubborn), "{seen:?}");
    assert!(led(&seen, cow), "{seen:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn its_body_is_the_same_after_its_chunk_unloads_and_after_a_restart() {
    hurry();
    let dir = scene::add(plugins::package_of("orewyn_test_mob_body"));
    let world_dir = tempfile::tempdir().unwrap();
    let config = config(Some(&world_dir.path().join("world")));
    let (instance, mut ann) = start(&dir, &config).await;
    let cow = herd(&instance, &mut ann, "strong").await;
    scene::give(&instance, "Ann", "iron_sword", 1);
    wait(&mut ann, 900).await;
    ann.attack(cow).await.unwrap();
    let seen = next(&mut ann, |s| health_of(s, cow).is_some_and(|h| h < 100.0)).await;
    assert_eq!(health_of(&seen, cow), Some(97.0), "{seen:?}");
    instance.command("herd guard");
    let seen = next(&mut ann, |s| !spawned(s, "skeleton").is_empty()).await;
    let guard = spawned(&seen, "skeleton")[0];
    let loaded = "dispenser[facing=west]{Items:[{Slot:0b,id:\"minecraft:iron_helmet\",count:1}]}";
    scene::block(&instance, [3, 63, 3], loaded);
    scene::block(&instance, [3, 63, 2], "redstone_block");
    next(&mut ann, |s| helmeted(s, guard)).await;

    scene::teleport(&instance, "Ann", [1000.0, 63.0, 0.0]);
    wait(&mut ann, 2000).await;
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let back = spawned(&seen, "cow")[0];
    scene::meet(&instance, "Ann", COW);
    wait(&mut ann, 900).await;
    ann.attack(back).await.unwrap();
    let seen = next(&mut ann, |s| health_of(s, back).is_some_and(|h| h < 97.0)).await;
    assert_eq!(health_of(&seen, back), Some(94.0), "{seen:?}");
    instance.shutdown().await;

    let (instance, mut ann) = start(&dir, &config).await;
    scene::teleport(&instance, "Ann", [1000.0, 63.0, 0.0]);
    wait(&mut ann, 2000).await;
    scene::teleport(&instance, "Ann", [0.5, 63.0, 0.5]);
    let seen = next(&mut ann, |s| {
        !spawned(s, "cow").is_empty()
            && spawned(s, "skeleton")
                .first()
                .is_some_and(|&g| helmeted(s, g))
    })
    .await;
    let again = spawned(&seen, "cow")[0];
    scene::meet(&instance, "Ann", COW);
    wait(&mut ann, 900).await;
    ann.attack(again).await.unwrap();
    let seen = next(&mut ann, |s| health_of(s, again).is_some_and(|h| h < 94.0)).await;
    assert_eq!(health_of(&seen, again), Some(91.0), "{seen:?}");
    instance.shutdown().await;
}
