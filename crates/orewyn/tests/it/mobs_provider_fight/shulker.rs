//! A shulker bullet, as a plugin's mob shoots it (`test:herd`): a client sees it follow, gets
//! Levitation where it is hit and can hit the bullet away (issue #2876).

use crate::common::{clock, scene};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Effected, Other, Seen, TestClient};

use super::{WORLD, hunted};
use crate::common::answers::until_client;
use crate::common::clock::InGame;
use crate::common::plugins;
use crate::common::worlds::{join, seen};
use crate::mobs_hurt::{next, spawned};

/// Ann, away from the skeleton, and the bullet that it shot at her. It shoots no more.
///
/// They stand on single blocks high above the flat ground: on some ticks the way of a bullet
/// strays far enough to break on that ground, as in vanilla, and in the air it comes back.
async fn shot_at() -> (Instance, TestClient, i32) {
    let (instance, ann, _) = hunted().await;
    aimed_at(instance, ann).await
}

/// Moves Ann and the skeleton apart, and waits for the shot.
async fn aimed_at(instance: Instance, mut ann: TestClient) -> (Instance, TestClient, i32) {
    for at in [[1, 99, 0], [6, 99, 0], [6, 99, 6]] {
        scene::block(&instance, at, "stone");
    }
    scene::teleport(&instance, "@e[type=skeleton,limit=1]", [1.5, 100.0, 0.5]);
    scene::teleport(&instance, "Ann", [6.5, 100.0, 0.5]);
    scene::give(&instance, "Ann", "shulker_shell", 1);
    let shot = next(&mut ann, |s| !spawned(s, "shulker_bullet").is_empty()).await;
    scene::clear(&instance, "Ann");
    (instance, ann, spawned(&shot, "shulker_bullet")[0])
}

#[tokio::test]
async fn it_follows_whom_the_mob_goes_for_and_lifts_them() {
    let (instance, mut ann, _) = shot_at().await;
    // Aside from the way that the bullet first took.
    scene::teleport(&instance, "Ann", [6.5, 100.0, 6.5]);

    let lifted = |e: &Effected| {
        matches!(
            e,
            Effected::Started {
                amplifier: 0,
                duration: 200,
                ..
            }
        )
    };
    let hurt = |e: &Effected| matches!(e, Effected::Health(h) if *h < 20.0);
    let deadline = clock::now() + Duration::from_secs(30);
    let mut got = Vec::new();
    while !(got.iter().any(lifted) && got.iter().any(hurt)) {
        assert!(clock::now() < deadline, "{got:#?}");
        got.extend(ann.effected_in(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_hit_takes_it_down() {
    let (instance, mut ann, bullet) = shot_at().await;

    let swatted = |s: &Seen| matches!(s, Seen::PlayedSound { name, .. } if name.ends_with("entity.shulker_bullet.hurt"));
    let deadline = clock::now() + Duration::from_secs(30);
    let mut got = Vec::new();
    while !got.iter().any(swatted) {
        assert!(clock::now() < deadline, "{got:#?}");
        ann.attack(bullet).await.unwrap();
        got.extend(seen(&mut ann, 100).await);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn one_in_flight_still_flies_at_its_target_after_a_restart() {
    let world = tempfile::tempdir().unwrap();
    let config = format!(
        "{WORLD}storage = \"vanilla:anvil\"\npath = {:?}\n",
        world.path().join("world").display()
    );
    let start = async || {
        let dir = plugins::packages_of(&["orewyn_test_flat", "orewyn_test_herd"]);
        plugins::start(&scene::add(dir), &config).await
    };
    let instance = start().await;
    let (mut ann, _) = join(&instance, "Ann").await;
    scene::summon(&instance, "skeleton", [1.5, 63.0, 0.5], "");
    next(&mut ann, |s| !spawned(s, "skeleton").is_empty()).await;
    let (instance, mut ann, _) = aimed_at(instance, ann).await;
    // The skeleton goes, so what lifts her later is the saved bullet.
    scene::kill(&instance, "@e[type=skeleton]");
    // A bullet that ticks without her forgets her, and one tick may come between her leaving
    // and the stop. A frozen game moves no bullet.
    scene::freeze(&instance, true);
    until_client(&mut ann, |c| c.ticking().is_some_and(|(_, frozen)| frozen)).await;
    drop(ann);
    instance.shutdown().await;

    let instance = start().await;
    // It does not tick before she is there, nor hit her before she reads her effects.
    scene::freeze(&instance, true);
    let (mut ann, _) = join(&instance, "Ann").await;
    let bullet = |o: &Other| !spawned(std::slice::from_ref(o), "shulker_bullet").is_empty();
    next(&mut ann, |s| s.iter().any(bullet)).await;
    scene::freeze(&instance, false);
    let lifted = |e: &Effected| matches!(e, Effected::Started { duration: 200, .. });
    let deadline = clock::now() + Duration::from_secs(30);
    let mut got = Vec::new();
    while !got.iter().any(lifted) {
        assert!(clock::now() < deadline, "{got:#?}");
        got.extend(ann.effected_in(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}
