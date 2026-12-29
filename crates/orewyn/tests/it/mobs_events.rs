//! `orewyn:world/entity-damage` and `entity-death`: a plugin hears of the blows that animals
//! take and of their deaths, and changes or cancels them.

use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::protocol::generated::types::InteractionHand;
use orewyn::tools::testclient::{Other, Seen, TestClient};

use crate::common;
use crate::mobs_hurt::{config, next, spawned};
use crate::potions::mobs::particles;
use common::building::{joined, start_plugins};
use common::{logs, plugins};

/// The metadata index of the health of a living entity.
const HEALTH: u8 = 9;

async fn ranch() -> (plugins::Dir, Instance, TestClient) {
    logs::capture();
    let dir = plugins::package_of("orewyn_test_mob_events");
    let instance = start_plugins(&dir, &config(None)).await;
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
    ann.others_in(Duration::from_millis(900)).await.unwrap();
    instance.command(&format!("tp Ann @e[type={kind},limit=1]"));
    ann.others_in(Duration::from_millis(200)).await.unwrap();
    ann.attack(id).await.unwrap();
    ann.others_in(Duration::from_secs(1)).await.unwrap()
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
    // It stands still, so that what it leaves falls within reach of Ann.
    let chicken = summon(&instance, &mut ann, "chicken", "{NoAI:1b}").await;
    instance.command("tp Ann @e[type=chicken,limit=1]");
    ann.others_in(Duration::from_millis(900)).await.unwrap();
    instance.command("tp Ann @e[type=chicken,limit=1]");
    ann.others_in(Duration::from_millis(200)).await.unwrap();
    ann.attack(chicken).await.unwrap();
    // The orbs and the items fall where she stands.
    let got = ann.seen_in(Duration::from_secs(3)).await.unwrap();
    let seven = |s: &Seen| matches!(s, Seen::Experience { total: 7, .. });
    assert!(got.iter().any(seven), "{got:?}");
    let lines = logs::lines();
    let death = lines.iter().find(|l| l.contains("death chicken"));
    assert!(
        death.is_some_and(|l| l.contains("minecraft:chicken") && l.contains("true")),
        "{lines:?}"
    );
    // A player is no mob that killed.
    assert!(!logs::has_line(&["slain chicken"]), "{lines:?}");
    instance.command("clear Ann diamond 0");
    ann.seen_in(Duration::from_secs(1)).await.unwrap();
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
async fn a_plugin_turns_a_villager_that_a_zombie_killed() {
    let (_dir, instance, mut ann) = ranch().await;
    let data = "{NoAI:1b,VillagerData:{profession:\"minecraft:librarian\",level:3,type:\"minecraft:snow\"}}";
    let villager = summon(&instance, &mut ann, "villager", data).await;
    let _ = summon(&instance, &mut ann, "zombie", "{NoAI:1b}").await;
    instance.command("bite @e[type=villager] @e[type=zombie]");
    let mut seen = next(&mut ann, |s| !spawned(s, "zombie_villager").is_empty()).await;
    seen.extend(ann.others_in(Duration::from_secs(1)).await.unwrap());
    let removed = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&villager));
    assert!(seen.iter().any(removed), "{seen:?}");
    assert!(
        logs::has_line(&["slain villager by zombie "]),
        "{:?}",
        logs::lines()
    );
    instance.command("looks @e[type=zombie_villager]");
    ann.others_in(Duration::from_secs(1)).await.unwrap();
    assert!(
        logs::has_line(&["looks", "minecraft:librarian", "minecraft:snow"]),
        "{:?}",
        logs::lines()
    );
}

#[tokio::test]
async fn a_plugin_hears_which_creeper_blew_up_a_mob() {
    let (_dir, instance, mut ann) = ranch().await;
    instance.command("gamerule mob_griefing false");
    // No creeper goes for her and no blast hurts her.
    instance.command("gamemode creative Ann");
    instance.command("clear Ann");
    instance.command("give Ann flint_and_steel");
    for (nbt, charged) in [("", ""), ("{powered:1b}", " charged")] {
        let chicken = summon(&instance, &mut ann, "chicken", "{NoAI:1b}").await;
        instance.command(&format!("summon creeper 2.5 63 0.5 {nbt}"));
        let seen = next(&mut ann, |s| !spawned(s, "creeper").is_empty()).await;
        let creeper = spawned(&seen, "creeper")[0];
        let uuid = seen.iter().find_map(|o| match o {
            Other::Spawned { id, uuid, .. } if *id == creeper => Some(uuid.as_u128()),
            _ => None,
        });
        ann.use_entity(creeper, InteractionHand::MainHand)
            .await
            .unwrap();
        let dead = |o: &Other| matches!(o, Other::Removed(ids) if ids.contains(&chicken));
        next(&mut ann, |s| s.iter().any(dead)).await;
        let uuid = uuid.unwrap_or_default();
        let line = format!("slain chicken by creeper {uuid:032x}{charged}");
        assert!(logs::has_line(&[&line]), "{:?}", logs::lines());
    }
    instance.shutdown().await;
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
    ann.others_in(Duration::from_millis(300)).await.unwrap();
    instance.command(&format!("setblock 5 63 {z} redstone_block"));
    let seen = ann.others_in(Duration::from_secs(1)).await.unwrap();
    (id, seen)
}
