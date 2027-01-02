//! A player's blows on mobs earn advancements (issue #3728).

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use super::{earned, saved};
use crate::bows::shoot;
use crate::common::building::{joined, mob_world, registry_id};
use crate::common::scene;
use crate::common::folders::vanilla_advancements;
use crate::common::worlds::seen;
use crate::environment::teleported;
use crate::mobs_hurt::until;

/// Down at a cow three blocks away, towards positive x and towards negative x.
const EAST: (f32, f32) = (-90.0, 17.0);
const WEST: (f32, f32) = (90.0, 17.0);

/// A cow that `NoAI` keeps where it is hit, and the number that the client knows it by.
async fn cow(instance: &Instance, ann: &mut TestClient, x: f64, z: f64) -> i32 {
    let wanted = registry_id("entity_type", "cow");
    instance.command(&format!("summon cow {x} 63 {z} {{NoAI:1b}}"));
    let mut got = Vec::new();
    until(ann, &mut got, |s| spawned(s, wanted).is_some()).await;
    spawned(&got, wanted).unwrap()
}

/// Ann holds only `item`.
async fn hold(instance: &Instance, ann: &mut TestClient, item: &str) {
    instance.command("clear Ann");
    instance.command(&format!("give Ann {item}"));
    seen(ann, 600).await;
}

fn spawned(seen: &[Other], wanted: i32) -> Option<i32> {
    seen.iter().find_map(|o| match o {
        Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
        _ => None,
    })
}

#[tokio::test]
async fn an_arrow_a_trident_and_a_mace_smash_on_mobs_earn_their_advancements() {
    let dir = tempfile::tempdir().unwrap();
    let folder = dir.path().join("world");
    vanilla_advancements(&folder);
    let config = format!(
        "{}storage = \"vanilla:anvil\"\npath = {:?}\n",
        mob_world("survival"),
        folder.display()
    );
    let instance = scene::start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();

    cow(&instance, &mut ann, 3.5, 0.5).await;
    hold(&instance, &mut ann, "bow").await;
    instance.command("give Ann arrow");
    seen(&mut ann, 600).await;
    shoot(&mut ann, EAST, 1_300).await;
    seen(&mut ann, 600).await;

    cow(&instance, &mut ann, -2.5, 0.5).await;
    hold(&instance, &mut ann, "trident").await;
    shoot(&mut ann, WEST, 1_300).await;
    seen(&mut ann, 600).await;

    hold(&instance, &mut ann, "mace").await;
    // A mace is ready again after 34 ticks.
    seen(&mut ann, 2_000).await;
    let target = cow(&instance, &mut ann, 0.5, 1.8).await;
    // A fall of 99 blocks adds 113 to the 6 of the mace.
    teleported(&instance, &mut ann, 163.0).await;
    for step in 1..10 {
        let y = 163.0 - 10.0 * f64::from(step);
        ann.move_in_air(0.5, y, 0.5).await.unwrap();
        // A tick keeps only the last move that reached it.
        seen(&mut ann, 120).await;
    }
    ann.move_in_air(0.5, 64.0, 0.5).await.unwrap();
    seen(&mut ann, 120).await;
    ann.attack(target).await.unwrap();
    seen(&mut ann, 600).await;
    drop(ann);
    instance.shutdown().await;

    let saved = saved(&folder);
    earned(&saved, "adventure/shoot_arrow", "shot_arrow");
    earned(&saved, "adventure/throw_trident", "shot_trident");
    earned(&saved, "adventure/overoverkill", "overoverkill");
}
