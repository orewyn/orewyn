//! The shots of a ghast and of a wither, as a plugin's mob shoots them (`test:herd`): a client
//! sees them explode, gets the Wither effect of a skull and hits a fireball back
//! (issue #2875), and
//! the fireball of the ender dragon (issue #2877).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::{Effected, Fought, TestClient};

use super::hunted;
use crate::common::building::state_of;
use crate::common::clock::InGame;
use crate::common::worlds::{seen, stays};
use crate::mobs_hurt::{next, spawned};

/// Where the skeleton's level shots pass at eye height, one block before Ann.
const WALL: [i32; 3] = [5, 64, 0];
/// Looking west, at the skeleton.
const WEST: f32 = 90.0;

/// What happens to `ann` until `done`.
async fn until(ann: &mut TestClient, done: impl Fn(&[Effected]) -> bool) -> Vec<Effected> {
    let deadline = clock::now() + Duration::from_secs(30);
    let mut seen = Vec::new();
    while !done(&seen) {
        assert!(clock::now() < deadline, "{seen:#?}");
        seen.extend(ann.effected_in(Duration::from_millis(100)).await.unwrap());
    }
    seen
}

#[tokio::test]
async fn its_large_fireball_explodes_on_whom_it_hits() {
    let (instance, mut ann, _) = hunted().await;
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    scene::give(&instance, "Ann", "fire_charge", 1);

    let seen = next(&mut ann, |s| !spawned(s, "fireball").is_empty()).await;
    assert!(!spawned(&seen, "fireball").is_empty());
    let mut fought = Vec::new();
    let deadline = clock::now() + Duration::from_secs(30);
    let hurt = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
    while !(fought.contains(&Fought::Exploded) && fought.iter().any(hurt)) {
        assert!(clock::now() < deadline, "{fought:#?}");
        fought.extend(ann.fought_in(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn its_wither_skull_gives_the_wither_effect() {
    let (instance, mut ann, _) = hunted().await;
    // A skull gives nothing on easy.
    scene::difficulty(&instance, "normal");
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    scene::give(&instance, "Ann", "wither_skeleton_skull", 1);

    let withered = |e: &Effected| {
        matches!(
            e,
            Effected::Started {
                amplifier: 1,
                duration: 200,
                ..
            }
        )
    };
    until(&mut ann, |s| s.iter().any(withered)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn only_the_blue_skull_breaks_obsidian() {
    let (instance, mut ann, _) = hunted().await;
    let [x, y, z] = WALL;
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    scene::block(&instance, [x, y, z], "obsidian");
    let obsidian = state_of("obsidian");
    let deadline = clock::now() + Duration::from_secs(30);
    while ann.block_at(x, y, z) != obsidian {
        assert!(clock::now() < deadline, "no obsidian");
        seen(&mut ann, 100).await;
    }
    scene::give(&instance, "Ann", "wither_skeleton_skull", 1);

    let mut fought = Vec::new();
    let deadline = clock::now() + Duration::from_secs(30);
    while !fought.contains(&Fought::Exploded) {
        assert!(clock::now() < deadline, "{fought:#?}");
        fought.extend(ann.fought_in(Duration::from_millis(100)).await.unwrap());
    }
    stays(&mut ann, 300, |ann| ann.block_at(x, y, z) == obsidian).await;

    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "nether_star", 1);
    let deadline = clock::now() + Duration::from_secs(30);
    while ann.block_at(x, y, z) == obsidian {
        assert!(clock::now() < deadline, "the obsidian stands");
        seen(&mut ann, 100).await;
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn its_dragon_fireball_leaves_a_cloud_that_harms() {
    let (instance, mut ann, _) = hunted().await;
    scene::teleport(&instance, "Ann", [6.5, 63.0, 0.5]);
    scene::give(&instance, "Ann", "dragon_breath", 1);

    let seen = next(&mut ann, |s| !spawned(s, "dragon_fireball").is_empty()).await;
    assert!(!spawned(&seen, "dragon_fireball").is_empty());
    next(&mut ann, |s| !spawned(s, "area_effect_cloud").is_empty()).await;
    // The skeleton shoots no more, so what hurts her is the cloud.
    scene::clear(&instance, "Ann");
    let hurt = |f: &Fought| matches!(f, Fought::Health(h) if *h < 20.0);
    let mut fought = Vec::new();
    let deadline = clock::now() + Duration::from_secs(30);
    while !fought.iter().any(hurt) {
        assert!(clock::now() < deadline, "{fought:#?}");
        fought.extend(ann.fought_in(Duration::from_millis(100)).await.unwrap());
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_players_hit_turns_its_fireball_back() {
    let (instance, mut ann, skeleton) = hunted().await;
    // A move of her own, as her client would have to confirm a teleport.
    ann.move_to(7.5, 63.0, 0.5).await.unwrap();
    ann.look(WEST, 0.0).await.unwrap();
    // A command could overtake the move, and the skeleton would aim where she stood before.
    ann.fought_in(Duration::from_millis(500)).await.unwrap();
    scene::give(&instance, "Ann", "fire_charge", 1);

    let shown = next(&mut ann, |s| !spawned(s, "fireball").is_empty()).await;
    let fireball = spawned(&shown, "fireball")[0];
    scene::clear(&instance, "Ann");

    // The fireball is Ann's once turned, so the skeleton that shot it is hurt by someone else.
    let hers = |f: &Fought| matches!(f, Fought::Damaged { id, cause: Some(c), .. } if *id == skeleton && *c != skeleton);
    let mut fought = Vec::new();
    let deadline = clock::now() + Duration::from_secs(30);
    while !fought.iter().any(hers) {
        assert!(clock::now() < deadline, "{fought:#?}");
        // It is out of reach at first, so swing until it is near enough.
        ann.attack(fireball).await.unwrap();
        fought.extend(ann.fought_in(Duration::from_millis(50)).await.unwrap());
    }
    instance.shutdown().await;
}
