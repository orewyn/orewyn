//! A shulker bullet, as a plugin's mob shoots it (`test:herd`): a client sees it follow, gets
//! Levitation where it is hit and can hit the bullet away (issue #2876).

use crate::common::{clock, scene};
use std::time::Duration;

use orewyn::tools::testclient::{Effected, Seen, TestClient};

use super::hunted;
use crate::common::clock::InGame;
use crate::common::worlds::seen;
use crate::mobs_hurt::{next, spawned};

/// Ann, away from the skeleton, and the bullet that it shot at her. It shoots no more.
///
/// They stand on single blocks high above the flat ground: on some ticks the way of a bullet
/// strays far enough to break on that ground, as in vanilla, and in the air it comes back.
async fn shot_at() -> (orewyn::instance::Instance, TestClient, i32) {
    let (instance, mut ann, _) = hunted().await;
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
