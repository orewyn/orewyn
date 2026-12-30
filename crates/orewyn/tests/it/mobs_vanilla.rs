//! The vanilla animals: a client sees one follow its food, walk about on its own, and stay
//! where it is when `[plugins]` turns it off. A bee does so in the air.

use crate::common::clock;
use crate::common::clock::{InGame, hurry};
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Other, TestClient};

use crate::common;
use common::building::{HOTBAR, item, joined, registry_id, start, with_mobs, world};

use crate::mobs_hurt::{next, spawned};

mod looks;
mod rabbit;

async fn cow_and_player(extra: &str) -> (Instance, TestClient, i32) {
    animal_and_player("cow", extra).await
}

/// A creative flat world with physics, a player at the spawn point and an animal east of them.
async fn animal_and_player(animal: &str, extra: &str) -> (Instance, TestClient, i32) {
    let config = with_mobs(&world("creative", 0.5, None));
    let instance = start(&format!("{config}{extra}"), "stone").await;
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

/// Holds `food` and waits for the animal to come and stop, no closer than `closest`.
async fn comes_for(animal: &str, food: &str, closest: f64) {
    let (instance, mut ann, id) = animal_and_player(animal, "").await;
    ann.set_creative_slot(HOTBAR, item(food)).await.unwrap();

    let near = |(x, _, z): (f64, f64, f64)| (x - 0.5).hypot(z - 0.5) < 3.0;
    let way = places(&mut ann, id, Duration::from_secs(30), near).await;
    let last = *way.last().expect("the animal moved");
    assert!(near(last), "{animal}: {last:?}");

    // It waits at 2.5 blocks and does not walk into the player.
    let after = places(&mut ann, id, Duration::from_secs(2), |_| false).await;
    for (x, _, z) in after {
        assert!((x - 0.5).hypot(z - 0.5) > closest, "{animal}: {x} {z}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_and_a_mooshroom_come_for_wheat() {
    comes_for("cow", "wheat", 1.2).await;
    comes_for("mooshroom", "wheat", 1.2).await;
}

#[tokio::test]
async fn a_sheep_comes_for_wheat() {
    comes_for("sheep", "wheat", 1.2).await;
}

#[tokio::test]
async fn a_pig_comes_for_a_carrot_on_a_stick() {
    comes_for("pig", "carrot_on_a_stick", 1.2).await;
}

#[tokio::test]
async fn a_goat_comes_for_wheat() {
    comes_for("goat", "wheat", 1.2).await;
}

#[tokio::test]
async fn a_bee_comes_for_a_flower() {
    // It glides on in the air after it stops flying, so it comes closer.
    comes_for("bee", "poppy", 0.3).await;
}

#[tokio::test]
async fn a_bee_flies_about_and_stays_off_the_ground() {
    let (instance, mut ann, bee) = animal_and_player("bee", "").await;

    let way = places(&mut ann, bee, Duration::from_secs(30), |_| false).await;

    // The floor is at 63. It went far from where it began, and still flies: it is in the air
    // above the floor, and rarely rests on it. How low it glides between two flights is chance,
    // as in vanilla, so no height above that of a block is asked of most of the watch.
    let left = |&(x, _, z): &(f64, f64, f64)| (x - 8.5).hypot(z - 0.5) > 3.0;
    assert!(way.iter().any(left), "{way:?}");
    let later = &way[way.len() / 2..];
    let aloft = later.iter().filter(|p| p.1 > 63.001).count();
    assert!(aloft * 4 > later.len() * 3, "{later:?}");
    assert!(later.iter().any(|p| p.1 > 63.9), "{later:?}");
    assert!(way.iter().all(|p| p.1 < 72.0), "{way:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_chicken_comes_for_seeds() {
    comes_for("chicken", "wheat_seeds", 1.2).await;
}

#[tokio::test]
async fn a_chicken_flaps_down_slowly() {
    let (instance, mut ann, _) = animal_and_player("cow", "").await;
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

#[tokio::test]
async fn a_cow_turns_its_head_to_a_player_near_it() {
    let (instance, mut ann, cow) = cow_and_player("").await;
    // Within 6 blocks, which wheat brings it to.
    ann.set_creative_slot(HOTBAR, item("wheat")).await.unwrap();

    // The player is west of it, which is a yaw of 90.
    let deadline = clock::now() + Duration::from_secs(30);
    let mut turned = false;
    while !turned && clock::now() < deadline {
        let seen = ann.others_in(Duration::from_millis(100)).await.unwrap();
        turned = seen.iter().any(
            |o| matches!(o, Other::HeadTurned(id, yaw) if *id == cow && (yaw - 90.0).abs() < 10.0),
        );
    }
    assert!(turned);
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_walks_about_on_its_own() {
    hurry();
    let (instance, mut ann, cow) = cow_and_player("").await;

    let left = |(x, _, z): (f64, f64, f64)| (x - 8.5).hypot(z - 0.5) > 1.0;
    let way = places(&mut ann, cow, Duration::from_secs(90), left).await;

    assert!(way.last().is_some_and(|&p| left(p)), "{way:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_cow_that_is_turned_off_stays_where_it_is() {
    let off = "\n[plugins]\n\"vanilla:mobs/cow\" = false\n";
    let (instance, mut ann, cow) = cow_and_player(off).await;
    ann.set_creative_slot(HOTBAR, item("wheat")).await.unwrap();

    let way = places(&mut ann, cow, Duration::from_secs(3), |_| false).await;

    for (x, _, z) in way {
        assert!((x - 8.5).abs() < 0.01 && (z - 0.5).abs() < 0.01, "{x} {z}");
    }
    instance.shutdown().await;
}
