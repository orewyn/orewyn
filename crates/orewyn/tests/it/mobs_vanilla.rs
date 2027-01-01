//! The vanilla animals with a plugin's bodies: a client sees a chicken flap down, and the looks
//! and drops of others.

use crate::common::clock;
use crate::common::clock::InGame;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{joined, registry_id, start, with_mobs, world};

use crate::mobs_hurt::{next, spawned};

mod land;
mod looks;
mod rabbit;

/// A creative flat world with physics, a player at the spawn point and an animal east of them.
async fn animal_and_player(animal: &str) -> (Instance, TestClient, i32) {
    let config = with_mobs(&world("creative", 0.5, None));
    let instance = start(&config, "stone").await;
    let mut ann = joined(&instance, "Ann").await;
    instance.command(&format!("summon {animal} 8.5 63 0.5"));
    let wanted = registry_id("entity_type", animal);
    let deadline = clock::now() + Duration::from_secs(10);
    while clock::now() < deadline {
        for seen in ann.others_in(Duration::from_millis(100)).await.unwrap() {
            if let Other::Spawned { id, kind, .. } = seen
                && kind == wanted
            {
                return (instance, ann, id);
            }
        }
    }
    panic!("no {animal} appeared");
}

/// Where the client is told the entity goes, until `done` says so or the time is up.
async fn places(
    client: &mut TestClient,
    of: i32,
    time: Duration,
    done: impl Fn((f64, f64, f64)) -> bool,
) -> Vec<(f64, f64, f64)> {
    let deadline = clock::now() + time;
    let mut places = Vec::new();
    while clock::now() < deadline && !places.last().is_some_and(|&p| done(p)) {
        for seen in client.others_in(Duration::from_millis(100)).await.unwrap() {
            if let Other::Moved { id, position, .. } = seen
                && id == of
            {
                places.push(position);
            }
        }
    }
    places
}

#[tokio::test]
async fn a_chicken_flaps_down_slowly() {
    let (instance, mut ann, _) = animal_and_player("cow").await;
    instance.command("summon chicken 8.5 80 4.5");
    let wanted = registry_id("entity_type", "chicken");
    let seen = next(&mut ann, |s| !spawned(s, "chicken").is_empty()).await;
    let chicken = seen
        .iter()
        .find_map(|o| match o {
            Other::Spawned { id, kind, .. } if *kind == wanted => Some(*id),
            _ => None,
        })
        .unwrap();

    // 17 blocks: under 2 seconds for a body that falls, over 7 for one that flaps.
    let early = places(&mut ann, chicken, Duration::from_secs(3), |_| false).await;
    let lowest = early.iter().map(|p| p.1).fold(80.0, f64::min);
    assert!((68.0..79.0).contains(&lowest), "{early:?}");

    let landed = |(_, y, _): (f64, f64, f64)| y < 63.1;
    let way = places(&mut ann, chicken, Duration::from_secs(20), landed).await;
    assert!(way.last().is_some_and(|&p| landed(p)), "{way:?}");
    instance.shutdown().await;
}
