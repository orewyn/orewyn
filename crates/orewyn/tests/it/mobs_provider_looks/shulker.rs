//! A shulker that the plugin of a world's mobs (`test:herd`) puts on a wall and opens.

use std::path::Path;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, EntityDataValue};
use orewyn::tools::testclient::{Other, TestClient};

use super::{WORLD, started, value};
use crate::bows::shoot;
use crate::common::clock::InGame;
use crate::common::worlds::join;
use crate::common::{logs, plugins};
use crate::mobs_hurt::{next, spawned};

/// The indices of the side that it sits on and of how far it peeks.
const FACE: u8 = 16;
const PEEK: u8 = 17;

/// Whether the shulker of `seen` is on a north wall and peeks this far.
fn on_the_wall(seen: &[Other], peeks: i8) -> bool {
    let Some(&mob) = spawned(seen, "shulker").first() else {
        return false;
    };
    matches!(
        value(seen, mob, FACE),
        Some(EntityDataValue::Direction {
            value: BlockFace::North
        })
    ) && matches!(
        value(seen, mob, PEEK),
        Some(EntityDataValue::Byte { value }) if *value == peeks
    )
}

#[tokio::test]
async fn a_client_sees_a_shulker_on_a_wall_open_and_shut() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann) = started(&dir.path().join("world")).await;
    // In the air, where it stays: nothing moves it.
    instance.command("summon shulker 2.5 66 2.5");
    let mut seen = next(&mut ann, |s| !spawned(s, "shulker").is_empty()).await;
    instance.command("give Ann feather");
    let before = seen.clone();
    seen.extend(
        next(&mut ann, |s| {
            on_the_wall(&[before.as_slice(), s].concat(), 100)
        })
        .await,
    );
    instance.command("clear Ann");
    instance.command("give Ann bone");
    let before = seen.clone();
    seen.extend(
        next(&mut ann, |s| {
            on_the_wall(&[before.as_slice(), s].concat(), 0)
        })
        .await,
    );
    let mob = spawned(&seen, "shulker")[0];
    let moved = seen
        .iter()
        .any(|o| matches!(o, Other::Moved { id, position, .. } if *id == mob && position.1 < 65.9));
    assert!(!moved, "{seen:#?}");
    instance.shutdown().await;
}

/// Towards positive x and down at the shulker, three blocks away.
const AT_THE_SHULKER: (f32, f32) = (-90.0, 18.0);

/// Ann, and a shulker of health on the floor east of her, which `test:mob-events` watches.
async fn range(world: &Path) -> (Instance, TestClient, i32) {
    let dir = plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
        "orewyn_test_mob_events",
    ]);
    let config = format!("{WORLD}path = {:?}\n", world.display());
    let instance = plugins::start(&dir, &config).await;
    logs::capture();
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    instance.command("summon shulker 3.5 63 0.5");
    let seen = next(&mut ann, |s| !spawned(s, "shulker").is_empty()).await;
    let mob = spawned(&seen, "shulker")[0];
    (instance, ann, mob)
}

/// Has Ann hold `item` until the shulker peeks `peeks`, so that its mind has seen it.
async fn hold(instance: &Instance, ann: &mut TestClient, mob: i32, item: &str, peeks: i8) {
    instance.command(&format!("give Ann {item}"));
    next(ann, |s| {
        matches!(value(s, mob, PEEK), Some(EntityDataValue::Byte { value }) if *value == peeks)
    })
    .await;
    instance.command("clear Ann");
    ann.others_in(Duration::from_millis(300)).await.unwrap();
}

/// Ann shoots one arrow at the shulker, and what she sees of it.
async fn arrow_at_it(instance: &Instance, ann: &mut TestClient) -> Vec<Other> {
    instance.command("give Ann bow");
    instance.command("give Ann arrow");
    let mut seen = ann.others_in(Duration::from_millis(600)).await.unwrap();
    shoot(ann, AT_THE_SHULKER, 1100).await;
    seen.extend(ann.others_in(Duration::from_secs(3)).await.unwrap());
    instance.command("clear Ann");
    seen
}

#[tokio::test]
async fn an_arrow_bounces_off_a_mob_that_turns_arrows_away_until_it_no_longer_does() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann, mob) = range(&dir.path().join("world")).await;
    hold(&instance, &mut ann, mob, "feather", 100).await;
    hold(&instance, &mut ann, mob, "bone", 0).await;

    let seen = arrow_at_it(&instance, &mut ann).await;
    assert!(!seen.contains(&Other::Damaged(mob)), "{seen:#?}");
    let arrow = spawned(&seen, "arrow")[0];
    // One that missed lies far behind the shulker.
    let landed = super::at(&seen, arrow).unwrap();
    assert!(landed.0 < 3.0, "{seen:#?}");
    assert!(!logs::has_line(&["hit ", "shulker"]));

    hold(&instance, &mut ann, mob, "feather", 100).await;
    let seen = arrow_at_it(&instance, &mut ann).await;
    assert!(seen.contains(&Other::Damaged(mob)), "{seen:#?}");
    assert!(logs::has_line(&["hit ", "shulker"]));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_list_with_what_is_no_projectile_is_refused_and_the_rest_applies() {
    let dir = tempfile::tempdir().unwrap();
    let (instance, mut ann, mob) = range(&dir.path().join("world")).await;
    hold(&instance, &mut ann, mob, "feather", 100).await;
    // It shuts, so the rest of the answer applies.
    hold(&instance, &mut ann, mob, "clock", 0).await;
    assert!(logs::has_line(&["what a mob turns away refused"]));
    let seen = arrow_at_it(&instance, &mut ann).await;
    assert!(seen.contains(&Other::Damaged(mob)), "{seen:#?}");
    instance.shutdown().await;
}
