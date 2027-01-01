//! `host:entities/any`: a plugin acts on a mob that it did not spawn and on a player,
//! named by a selector, and another client sees each act (ADR-0642).

use crate::common::clock::{self, InGame};
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common::building::{joined, registry_id, start_plugins};
use crate::common::mobs::byte;
use crate::common::mobs::removed;
use crate::common::plugins;
use crate::mobs_hurt::{config, next, spawned};

/// The metadata index of the health, and the bit of the glow in the flags at index 0.
const HEALTH: u8 = 9;
const GLOWING: i8 = 0x40;

/// Runs `any <line>` and reads what `ann` sees until `done` holds.
async fn act(
    instance: &Instance,
    ann: &mut TestClient,
    line: &str,
    done: impl Fn(&[Other]) -> bool,
) {
    instance.command(&format!("any {line}"));
    next(ann, done).await;
}

pub(crate) fn health(of: &[Other], entity: i32, wanted: f32) -> bool {
    of.iter().any(|o| {
        matches!(o, Other::Described { id, values } if *id == entity && values.iter().any(|v| {
            matches!(v, (HEALTH, EntityDataValue::Float { value }) if value.to_bits() == wanted.to_bits())
        }))
    })
}

fn moved(of: &[Other], entity: i32, to: impl Fn((f64, f64, f64), f32) -> bool) -> bool {
    of.iter().any(|o| {
        matches!(o, Other::Moved { id, position, rotation } if *id == entity && to(*position, rotation.0))
    })
}

fn helmet(of: &[Other], entity: i32) -> bool {
    let worn = (5, Some(registry_id("item", "diamond_helmet")));
    of.iter().any(
        |o| matches!(o, Other::Equipped { id, slots } if *id == entity && slots.contains(&worn)),
    )
}

async fn summon(instance: &Instance, ann: &mut TestClient, kind: &str) -> i32 {
    scene::summon(instance, kind, [3.5, 63.0, 0.5], "");
    let seen = next(ann, |s| !spawned(s, kind).is_empty()).await;
    spawned(&seen, kind)[0]
}

#[tokio::test]
async fn a_plugin_acts_on_a_mob_and_a_player_that_a_selector_names() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    let cow = summon(&instance, &mut ann, "cow").await;

    act(&instance, &mut ann, "teleport @e[type=cow]", |s| {
        moved(s, cow, |(x, _, z), _| (x - 6.5).hypot(z - 6.5) < 1.0)
    })
    .await;
    act(&instance, &mut ann, "glow @e[type=cow]", |s| {
        byte(s, cow, 0).is_some_and(|f| f & GLOWING != 0)
    })
    .await;
    act(&instance, &mut ann, "unglow @e[type=cow]", |s| {
        byte(s, cow, 0).is_some_and(|f| f & GLOWING == 0)
    })
    .await;
    act(&instance, &mut ann, "shrink @e[type=cow]", |s| {
        health(s, cow, 5.0)
    })
    .await;
    act(&instance, &mut ann, "damage @e[type=cow]", |s| {
        health(s, cow, 3.0) && s.contains(&Other::Damaged(cow))
    })
    .await;
    act(&instance, &mut ann, "equip @e[type=cow]", |s| {
        helmet(s, cow)
    })
    .await;
    act(&instance, &mut ann, "push @e[type=cow]", |s| {
        moved(s, cow, |(_, y, _), _| y > 63.5)
    })
    .await;
    instance.command("any kill @e[type=cow]");
    let death = next(&mut ann, |s| {
        s.contains(&Other::Signalled(cow, 3)) && removed(s, cow)
    })
    .await;
    let drops = spawned(&death, "item");
    assert!(!drops.is_empty(), "{death:#?}");
    // `kill` takes away what is no mob, such as what the cow dropped.
    act(&instance, &mut ann, "kill @e[type=item]", |s| {
        drops.iter().all(|&item| removed(s, item))
    })
    .await;
    let second = summon(&instance, &mut ann, "cow").await;
    // A modifier lowers the maximum of a cow, and its health with it (#1732).
    act(&instance, &mut ann, "wither @e[type=cow]", |s| {
        health(s, second, 4.0)
    })
    .await;
    act(&instance, &mut ann, "remove @e[type=cow]", |s| {
        removed(s, second)
    })
    .await;

    let _bob = joined(&instance, "Bob").await;
    let seen = next(&mut ann, |s| !spawned(s, "player").is_empty()).await;
    let bob = spawned(&seen, "player")[0];
    act(&instance, &mut ann, "turn Bob", |s| {
        moved(s, bob, |_, yaw| (yaw - 90.0).abs() < 2.0)
    })
    .await;
    act(&instance, &mut ann, "equip Bob", |s| helmet(s, bob)).await;
    act(&instance, &mut ann, "damage Bob", |s| {
        s.contains(&Other::Damaged(bob))
    })
    .await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_kills_a_summoned_armour_stand() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    let stand = summon(&instance, &mut ann, "armor_stand").await;
    instance.command("any kill @e[type=armor_stand]");
    next(&mut ann, |s| removed(s, stand)).await;
    instance.shutdown().await;
}

/// Runs `any <what> <who>` until `ann` hears each of `wanted`, and returns what the last run
/// told. A change shows from the tick after it was made.
async fn told(
    instance: &Instance,
    ann: &mut TestClient,
    line: &str,
    wanted: &[&str],
) -> Vec<String> {
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        instance.command(&format!("any {line}"));
        let seen = ann.seen_in(Duration::from_millis(500)).await.unwrap();
        let told: Vec<String> = seen
            .into_iter()
            .filter_map(|s| match s {
                Seen::Message(m) => Some(m),
                _ => None,
            })
            .collect();
        if wanted.iter().all(|w| told.iter().any(|m| m.contains(w))) {
            return told;
        }
        assert!(clock::now() < deadline, "{told:#?}");
    }
}

#[tokio::test]
async fn a_plugin_tags_a_player_and_a_mob_that_the_tag_selector_then_finds() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    summon(&instance, &mut ann, "cow").await;
    let _bob = joined(&instance, "Bob").await;

    instance.command("any tag @e[type=cow]");
    instance.command("any tag Ann");
    let both = ["minecraft:cow [marked]", "minecraft:player [marked]"];
    let found = told(&instance, &mut ann, "tags @e[tag=marked]", &both).await;
    // Bob has no tag.
    assert_eq!(found.len(), 2, "{found:#?}");

    instance.command("any untag @e[type=cow]");
    let untagged = ["minecraft:cow []"];
    told(&instance, &mut ann, "tags @e[type=cow]", &untagged).await;
    let found = told(
        &instance,
        &mut ann,
        "tags @e[tag=marked]",
        &["minecraft:player"],
    )
    .await;
    assert_eq!(found.len(), 1, "{found:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_eye_height_of_a_player_in_each_pose_and_of_a_mob() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    summon(&instance, &mut ann, "cow").await;

    let cow = ["minecraft:cow eyes Some(1.3)"];
    told(&instance, &mut ann, "eyes @e[type=cow]", &cow).await;
    let standing = ["minecraft:player eyes Some(1.62)"];
    told(&instance, &mut ann, "eyes Ann", &standing).await;
    ann.sneak(true).await.unwrap();
    let sneaking = ["minecraft:player eyes Some(1.27)"];
    told(&instance, &mut ann, "eyes Ann", &sneaking).await;
    ann.sneak(false).await.unwrap();
    told(&instance, &mut ann, "eyes Ann", &standing).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_reads_the_attributes_of_a_mob_and_a_player() {
    let dir = scene::add(plugins::package_of("orewyn_test_entities"));
    let instance = start_plugins(&dir, &config(None)).await;
    let mut ann = joined(&instance, "Ann").await;
    summon(&instance, &mut ann, "cow").await;
    // What nobody set is the value of the mob's own type (#2492).
    let own = ["minecraft:cow 10 []"];
    told(&instance, &mut ann, "read @e[type=cow]", &own).await;
    instance.command("any shrink @e[type=cow]");
    instance.command("any wither @e[type=cow]");
    let both = ["minecraft:cow 5 [test:wither -6]"];
    told(&instance, &mut ann, "read @e[type=cow]", &both).await;
    let player = ["minecraft:player 20 []"];
    told(&instance, &mut ann, "read Ann", &player).await;
    // What a mob wears counts in its value.
    told(
        &instance,
        &mut ann,
        "armor @e[type=cow]",
        &["minecraft:cow armor 0"],
    )
    .await;
    instance.command("any equip @e[type=cow]");
    told(
        &instance,
        &mut ann,
        "armor @e[type=cow]",
        &["minecraft:cow armor 3"],
    )
    .await;
    instance.shutdown().await;
}
