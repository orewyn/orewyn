//! The wind charge of a breeze, as a plugin's mob shoots it (`test:herd`): a client sees it
//! is pushed by its burst and hits it back (issues #2879).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::Fought;

use super::{hunted, hunted_from};
use crate::common::clock::InGame;
use crate::mobs_hurt::{next, spawned};

/// Looking west, at the skeleton.
const WEST: f32 = 90.0;

#[tokio::test]
async fn the_burst_of_its_breeze_charge_pushes() {
    let (instance, mut ann, _) = hunted().await;
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    scene::give(&instance, "Ann", "breeze_rod", 1);

    let seen = next(&mut ann, |s| !spawned(s, "breeze_wind_charge").is_empty()).await;
    assert!(!spawned(&seen, "breeze_wind_charge").is_empty());
    let pushed =
        |f: &Fought| matches!(f, Fought::Impulse { velocity, .. } if *velocity != (0.0, 0.0, 0.0));
    let mut fought = Vec::new();
    let deadline = clock::now() + Duration::from_secs(30);
    while !fought.iter().any(pushed) {
        assert!(clock::now() < deadline, "{fought:#?}");
        fought.extend(ann.fought_in(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_players_hit_turns_its_breeze_charge_back() {
    // Far enough that the charge is in the air for most of a second before it meets her. She
    // does not move, so that no command can overtake her and have the skeleton aim past her.
    let (instance, mut ann, skeleton) = hunted_from(-11.5).await;
    ann.look(WEST, 0.0).await.unwrap();
    scene::give(&instance, "Ann", "breeze_rod", 1);

    let shown = next(&mut ann, |s| !spawned(s, "breeze_wind_charge").is_empty()).await;
    let charge = spawned(&shown, "breeze_wind_charge")[0];
    scene::clear(&instance, "Ann");

    // The charge is Ann's once turned, so the skeleton that shot it is hurt by someone else.
    let hers = |f: &Fought| matches!(f, Fought::Damaged { id, cause: Some(c), .. } if *id == skeleton && *c != skeleton);
    let mut fought = Vec::new();
    let deadline = clock::now() + Duration::from_secs(30);
    while !fought.iter().any(hers) {
        assert!(clock::now() < deadline, "{fought:#?}");
        // It is out of reach at first, so swing until it is near enough.
        ann.attack(charge).await.unwrap();
        fought.extend(ann.fought_in(Duration::from_millis(50)).await.unwrap());
    }
    instance.shutdown().await;
}
