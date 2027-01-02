//! Mobs of a plugin that fight (`test:herd`): a client sees a skeleton go for whom the plugin
//! chose and leave them, hit with the plugin's damage and effect, hit a cow, hit back, and
//! shoot an arrow whose kill is its own, spit at them as a llama does and throw an ice ball. A sitting pet that is hurt stands up.

mod breeze;
mod hurting;
mod shulker;

use crate::common::clock;
use crate::common::clock::{InGame, hurry};
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Fought, Other, TestClient};

use crate::common;
use crate::common::fights::fight;
use crate::mobs_hurt::{next, spawned};
use crate::mobs_taming;
use common::logs;
use common::mobs::byte;
use common::plugins;
use common::worlds::{join, none_in, others_until};

/// The metadata of `Mob`: its flags, of which 4 is the raised arms.
const MOB_FLAGS: u8 = 15;

const WORLD: &str = "[worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
    game-mode = \"survival\"\ngenerator = \"test:flat\"\nphysics = \"vanilla:physics\"\n\
    mobs = \"test:herd\"\nspawn = [0.5, 63.0, 0.5]\n";

/// Ann in survival with a skeleton beside her.
async fn hunted() -> (Instance, TestClient, i32) {
    hunted_from(1.5).await
}

/// Ann in survival at x = 0.5 with a skeleton at `x`, in line with her along that axis.
async fn hunted_from(x: f64) -> (Instance, TestClient, i32) {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
    ]));
    let instance = plugins::start(&dir, WORLD).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    scene::summon(&instance, "skeleton", [x, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "skeleton").is_empty()).await;
    let skeleton = spawned(&seen, "skeleton")[0];
    (instance, ann, skeleton)
}

fn hurt_by(seen: &[Fought], who: i32) -> Option<i32> {
    seen.iter().find_map(|f| match f {
        Fought::Damaged {
            id,
            cause: Some(cause),
            ..
        } if *cause == who => Some(*id),
        _ => None,
    })
}

#[tokio::test]
async fn it_hits_whom_the_plugin_chose_with_its_damage_and_effect_and_leaves_them() {
    let (instance, mut ann, skeleton) = hunted().await;
    scene::give(&instance, "Ann", "carrot", 1);

    // 3 damage, which the difficulty of these worlds, easy, makes 2.5. Then the poison.
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    let poisoned = |e: &Effected| {
        matches!(
            e,
            Effected::Started {
                amplifier: 0,
                duration: 100,
                ..
            }
        )
    };
    while !(seen.contains(&Effected::Health(17.5)) && seen.iter().any(poisoned)) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.effected_in(Duration::from_millis(100)).await.unwrap());
    }

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "wheat", 1);
    next(&mut ann, |s| {
        byte(s, skeleton, MOB_FLAGS).is_some_and(|flags| flags & 4 == 0)
    })
    .await;
    // Longer than the time between two hits.
    let hits = |f: &Fought| hurt_by(std::slice::from_ref(f), skeleton).is_some();
    let read = async |c: &mut TestClient, time| c.fought_for(time).await;
    none_in(&mut ann, 3_000, read, hits).await;
    instance.shutdown().await;
}

/// The UUID of the skeleton that the plugin was told hurt a player by `damage`.
async fn told_of(damage: &str) -> String {
    let start = format!("hurt by skeleton {damage} ");
    let deadline = clock::now() + Duration::from_secs(30);
    loop {
        let lines = logs::lines();
        let found = lines.iter().find_map(|l| l.split_once(&start));
        if let Some((_, after)) = found {
            return after.chars().take(32).collect();
        }
        assert!(clock::now() < deadline, "{lines:#?}");
        clock::sleep(Duration::from_millis(50)).await;
    }
}

#[tokio::test]
async fn the_plugin_is_told_which_mob_hit_a_player() {
    logs::capture();
    let (instance, mut ann, skeleton) = hunted().await;
    scene::give(&instance, "Ann", "carrot", 1);
    let uuid = told_of("minecraft:mob_attack").await;

    // The ID names the skeleton, to a command as to a mind.
    scene::clear(&instance, "Ann");
    scene::teleport(&instance, &uuid, [3.5, 63.0, 3.5]);
    let there = |o: &Other| {
        matches!(o, Other::Moved { id, position: (x, _, z), .. }
            if *id == skeleton && (x - 3.5).abs() < 0.5 && (z - 3.5).abs() < 0.5)
    };
    others_until(&mut ann, |got| got.iter().any(there)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn it_is_told_of_a_cow_near_it_and_hits_it() {
    let (instance, mut ann, skeleton) = hunted().await;
    scene::summon(&instance, "cow", [2.5, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "cow").is_empty()).await;
    let cow = spawned(&seen, "cow")[0];
    scene::give(&instance, "Ann", "potato", 1);

    let seen = fight(&mut ann, |s| hurt_by(s, skeleton).is_some()).await;
    assert_eq!(hurt_by(&seen, skeleton), Some(cow), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn it_hits_back_at_whoever_hurt_it() {
    let (instance, mut ann, skeleton) = hunted().await;
    ann.attack(skeleton).await.unwrap();

    fight(&mut ann, |s| s.contains(&Fought::Health(17.5))).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn its_arrows_kill_and_the_death_names_it() {
    hurry();
    logs::capture();
    let (instance, mut ann, _) = hunted().await;
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    scene::give(&instance, "Ann", "bamboo", 1);

    let seen = fight(&mut ann, |s| s.iter().any(|f| matches!(f, Fought::Died(_)))).await;
    let died = Fought::Died("death.attack.arrow(Ann,Skeleton)".to_owned());
    assert!(seen.contains(&died), "{seen:#?}");
    // The plugin was told who shot, too.
    told_of("minecraft:arrow").await;
    instance.shutdown().await;
}

#[tokio::test]
async fn its_arrows_give_the_effects_and_damage_of_the_shot() {
    let (instance, mut ann, _) = hunted().await;
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    scene::give(&instance, "Ann", "spider_eye", 1);

    let poisoned = |e: &Effected| matches!(e, Effected::Started { duration: 100, .. });
    let hurt = |e: &Effected| matches!(e, Effected::Health(h) if *h < 20.0);
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !(seen.iter().any(hurt) && seen.iter().any(poisoned)) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.effected_in(Duration::from_millis(100)).await.unwrap());
    }
    // An arrow of 8 damage, which easy makes 5. A plain one would take 3.
    let first = seen.iter().find(|e| hurt(e));
    assert_eq!(first, Some(&Effected::Health(15.0)), "{seen:#?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn its_llama_spit_hurts_and_is_its_own() {
    let (instance, mut ann, skeleton) = hunted().await;
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    // Bob watches for the spit: reading for it drops the hit, which can come right after.
    // The plugin still shoots at Ann, whose ID is the lower one.
    let (mut bob, _) = join(&instance, "Bob").await;
    scene::give(&instance, "Ann", "feather", 1);

    let seen = fight(&mut ann, |s| s.contains(&Fought::Health(19.0))).await;
    assert!(hurt_by(&seen, skeleton).is_some(), "{seen:#?}");
    next(&mut bob, |s| !spawned(s, "llama_spit").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn its_ice_ball_flies_and_hurts_and_is_its_own() {
    let (instance, mut ann, skeleton) = hunted().await;
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    // Bob watches for the ball: reading for it drops the hit, which can come right after.
    // The plugin still throws at Ann, whose ID is the lower one.
    let (mut bob, _) = join(&instance, "Bob").await;
    scene::give(&instance, "Ann", "ice_ball", 1);

    // 2 blocks a tick, less what it loses on the way, times 1.3, rounded up: 3, which
    // easy makes 2.5.
    let seen = fight(&mut ann, |s| s.contains(&Fought::Health(17.5))).await;
    assert!(hurt_by(&seen, skeleton).is_some(), "{seen:#?}");
    next(&mut bob, |s| !spawned(s, "ice_ball").is_empty()).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn a_sitting_pet_that_is_hurt_stands_up() {
    let (instance, mut ann, _) = hunted().await;
    let wolf = mobs_taming::tame(&instance, &mut ann, "").await;
    let mut bob = join(&instance, "Bob").await.0;
    scene::meet(&instance, "Bob", "@e[type=wolf,limit=1]");
    let seen = next(&mut bob, |s| !spawned(s, "wolf").is_empty()).await;
    bob.attack(spawned(&seen, "wolf")[0]).await.unwrap();

    // Its flags say that it is tamed, and no longer that it sits.
    let stands = Some(mobs_taming::TAMED);
    next(&mut ann, |s| mobs_taming::flags(s, wolf) == stands).await;
    instance.shutdown().await;
}
