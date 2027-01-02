//! Zombies: a client sees them burn in the sun unless they wear a helmet, break a door in a
//! hard world, and leave experience and their loot.

use crate::common::clock;
use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::EntityDataValue;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use crate::common::scene::start;
use common::building::{joined, passes, state};
use common::mobs::removed;
use common::worlds::{no_others_for, watch};

use crate::mobs_hurt::{config, next, spawned};

/// The metadata of a mob: whether it is a baby.
const BABY: u8 = 16;
/// The bit of the flames in the shared flags.
const ON_FIRE: i8 = 0x01;

/// Ann in survival, at night, in a world of the `difficulty`.
async fn night(difficulty: &str) -> (Instance, TestClient) {
    let instance = start(&config(None), "stone").await;
    let ann = joined(&instance, "Ann").await;
    instance.command(&format!("difficulty {difficulty}"));
    instance.command("time set midnight");
    // A test names a zombie by its type, so only its own may be there.
    instance.command("gamerule spawn_mobs false");
    (instance, ann)
}

/// Summons a zombie with the `data` at `at`, and returns its ID.
async fn zombie(instance: &Instance, ann: &mut TestClient, at: &str, data: &str) -> i32 {
    instance.command(&format!("summon zombie {at} {data}"));
    let seen = next(ann, |s| !spawned(s, "zombie").is_empty()).await;
    spawned(&seen, "zombie")[0]
}

fn value_of(seen: &[Other], mob: i32, index: u8) -> Option<&EntityDataValue> {
    seen.iter().rev().find_map(|o| match o {
        Other::Described { id, values } if *id == mob => {
            values.iter().find(|(i, _)| *i == index).map(|(_, v)| v)
        }
        _ => None,
    })
}

fn burns(seen: &[Other], mob: i32) -> bool {
    matches!(value_of(seen, mob, 0), Some(EntityDataValue::Byte { value }) if value & ON_FIRE != 0)
}

#[tokio::test]
async fn a_zombie_burns_in_the_sun_and_not_in_water() {
    hurry();
    let (instance, mut ann) = night("normal").await;
    instance.command("gamemode creative Ann");
    // A shaft that holds the second one in water, open to the sky.
    instance.command("fill 2 63 2 4 65 4 stone");
    instance.command("fill 3 64 3 3 65 3 air");
    instance.command("setblock 3 63 3 water");
    let dry = zombie(&instance, &mut ann, "-4.5 63 0.5", "{IsBaby:0b}").await;
    instance.command("summon zombie 3.5 63 3.5 {IsBaby:0b,NoAI:1b}");
    let seen = next(&mut ann, |s| !spawned(s, "zombie").is_empty()).await;
    let wet = spawned(&seen, "zombie")[0];
    let lit = |o: &Other| burns(std::slice::from_ref(o), dry);
    no_others_for(&mut ann, 5_000, lit).await;

    instance.command("time set noon");
    let mut seen = next(&mut ann, |s| {
        burns(s, dry) && s.contains(&Other::Damaged(dry))
    })
    .await;
    let lit = |o: &Other| burns(std::slice::from_ref(o), wet);
    seen.extend(no_others_for(&mut ann, 3_000, lit).await);
    assert!(!burns(&seen, wet), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_helmet_keeps_the_sun_off() {
    let (instance, mut ann) = night("normal").await;
    instance.command("gamemode creative Ann");
    let data = "{IsBaby:0b,equipment:{head:{id:\"minecraft:iron_helmet\",count:1}}}";
    let id = zombie(&instance, &mut ann, "2.5 63 0.5", data).await;
    instance.command("time set noon");
    // The sun is up once what was summoned after that is there.
    watch(&instance, &mut ann, |_: &[Other]| true).await;
    let lit = |o: &Other| burns(std::slice::from_ref(o), id);
    no_others_for(&mut ann, 5_000, lit).await;
    instance.shutdown().await;
}

/// Ann in a hard world, and a door breaker at a door.
async fn besieged(rules: &[&str]) -> (Instance, TestClient) {
    let (instance, mut ann) = night("hard").await;
    for rule in rules {
        instance.command(&format!("gamerule {rule}"));
    }
    instance.command("gamemode creative Ann");
    instance.command("setblock 0 63 3 oak_door[half=lower,facing=north]");
    instance.command("setblock 0 64 3 oak_door[half=upper,facing=north]");
    passes(&mut ann, [0, 63, 3], "oak_door[half=lower,facing=north]").await;
    zombie(&instance, &mut ann, "0.5 63 4.5", "{CanBreakDoors:1b}").await;
    (instance, ann)
}

/// Waits until the door is gone.
async fn broken(ann: &mut TestClient) {
    // A door alone takes 12 s of ticks to break, and ticks run late on a busy machine.
    let air = state("air");
    let deadline = clock::now() + Duration::from_secs(60);
    while ann.block_at(0, 63, 3) != air {
        assert!(clock::now() < deadline, "the door still stands");
        ann.others_in(Duration::from_millis(100)).await.unwrap();
    }
}

#[tokio::test]
async fn a_door_breaker_of_a_hard_world_breaks_the_door() {
    hurry();
    let (instance, mut ann) = besieged(&[]).await;

    broken(&mut ann).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_door_stays_whole_while_mobs_may_not_grief() {
    hurry();
    let (instance, mut ann) = besieged(&["mob_griefing false"]).await;

    // Longer than the 12 seconds that it takes to break.
    let cracked = |o: &Other| matches!(o, Other::Cracked { .. });
    no_others_for(&mut ann, 20_000, cracked).await;

    // It waited at the door all along: with the rule back on it breaks it.
    instance.command("gamerule mob_griefing true");
    broken(&mut ann).await;
    instance.shutdown().await;
}

/// Summons a zombie with the `data` beside Ann, kills it, and returns its ID and what she
/// saw of it.
async fn kill(instance: &Instance, ann: &mut TestClient, data: &str) -> (i32, Vec<Other>) {
    instance.command(&format!("summon zombie 1.5 63 0.5 {data}"));
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = next(ann, |s| !spawned(s, "zombie").is_empty()).await;
    let id = spawned(&seen, "zombie")[0];
    while !seen.contains(&Other::Signalled(id, 3)) {
        assert!(clock::now() < deadline, "{seen:#?}");
        instance.command("tp Ann @e[type=zombie,limit=1]");
        seen.extend(ann.others_in(Duration::from_millis(900)).await.unwrap());
        ann.attack(id).await.unwrap();
        seen.extend(ann.others_in(Duration::from_millis(100)).await.unwrap());
    }
    // Its body goes a second later.
    if !removed(&seen, id) {
        seen.extend(next(ann, |s| removed(s, id)).await);
    }
    (id, seen)
}

#[tokio::test]
async fn a_killed_baby_shows_as_one_and_leaves_experience() {
    let (instance, mut ann) = night("normal").await;
    instance.command("give Ann netherite_sword");
    let (id, seen) = kill(&instance, &mut ann, "{IsBaby:1b}").await;
    let baby = EntityDataValue::Boolean { value: true };
    assert_eq!(value_of(&seen, id, BABY), Some(&baby), "{seen:#?}");
    assert!(!spawned(&seen, "experience_orb").is_empty(), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn killed_zombies_leave_their_loot() {
    let (instance, mut ann) = night("normal").await;
    instance.command("give Ann netherite_sword");
    // One in three leaves no rotten flesh, so kill until one does.
    let mut dropped = false;
    for _ in 0..15 {
        let (_, seen) = kill(&instance, &mut ann, "{IsBaby:0b}").await;
        dropped = !spawned(&seen, "item").is_empty();
        if dropped {
            break;
        }
    }
    assert!(dropped);
    instance.shutdown().await;
}
