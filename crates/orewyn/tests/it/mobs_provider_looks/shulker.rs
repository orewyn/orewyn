//! A shulker that the plugin of a world's mobs (`test:herd`) puts on a wall and opens.

use crate::common::clock::ticks_pass;
use crate::common::scene;
use std::path::Path;

use orewyn::instance::Instance;
use orewyn::protocol::generated::types::{BlockFace, EntityDataValue, InteractionHand};
use orewyn::tools::testclient::{Other, TestClient};

use super::{WORLD, started, value};
use crate::bows::shoot;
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
    scene::summon(&instance, "shulker", [2.5, 66.0, 2.5], "");
    let mut seen = next(&mut ann, |s| !spawned(s, "shulker").is_empty()).await;
    scene::give(&instance, "Ann", "feather", 1);
    let before = seen.clone();
    seen.extend(
        next(&mut ann, |s| {
            on_the_wall(&[before.as_slice(), s].concat(), 100)
        })
        .await,
    );
    scene::clear(&instance, "Ann");
    scene::give(&instance, "Ann", "bone", 1);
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

/// The same at one six blocks away, which an arrow reaches in its second tick.
const AT_THE_FAR_SHULKER: (f32, f32) = (-90.0, 9.0);

/// A shulker of health on the floor, which `test:mob-events` watches. Ann stands west of it
/// with a bow, and Bob holds what its mind is shown.
struct Range {
    instance: Instance,
    ann: TestClient,
    _bob: TestClient,
    mob: i32,
}

async fn range(world: &Path, shulker_x: f64) -> Range {
    let dir = scene::add(plugins::packages_of(&[
        "orewyn_test_flat",
        "orewyn_test_herd",
        "orewyn_test_mob_events",
    ]));
    let config = format!("{WORLD}path = {:?}\n", world.display());
    let instance = plugins::start(&dir, &config).await;
    logs::capture();
    let (mut ann, _) = join(&instance, "Ann").await;
    let (bob, _) = join(&instance, "Bob").await;
    // Out of the way of the arrows.
    scene::teleport(&instance, "Bob", [0.5, 63.0, 4.5]);
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    scene::give(&instance, "Ann", "bow", 1);
    scene::give(&instance, "Ann", "arrow", 8);
    scene::summon(&instance, "shulker", [shulker_x, 63.0, 0.5], "");
    let seen = next(&mut ann, |s| !spawned(s, "shulker").is_empty()).await;
    let mob = spawned(&seen, "shulker")[0];
    Range {
        instance,
        ann,
        _bob: bob,
        mob,
    }
}

impl Range {
    /// Has Bob hold `item` until the shulker peeks `peeks`, so that its mind has seen it.
    async fn show(&mut self, item: &str, peeks: i8) {
        let mob = self.mob;
        scene::stack(&self.instance, "Bob", item);
        next(&mut self.ann, |s| {
            matches!(value(s, mob, PEEK), Some(EntityDataValue::Byte { value }) if *value == peeks)
        })
        .await;
        scene::clear(&self.instance, "Bob");
    }

    /// Ann shoots an arrow at the shulker. What she sees until `done`.
    async fn shoot_until(&mut self, done: impl Fn(&[Other]) -> bool) -> Vec<Other> {
        shoot(&mut self.ann, AT_THE_SHULKER, 1100).await;
        next(&mut self.ann, done).await
    }
}

/// Whether the arrow of `seen` lies on the floor.
fn landed(seen: &[Other]) -> Option<(f64, f64, f64)> {
    let arrow = *spawned(seen, "arrow").first()?;
    super::at(seen, arrow).filter(|at| at.1 < 63.1)
}

#[tokio::test]
async fn an_arrow_bounces_off_a_mob_that_turns_arrows_away_until_it_no_longer_does() {
    let dir = tempfile::tempdir().unwrap();
    let mut range = range(&dir.path().join("world"), 3.5).await;
    range.show("feather", 100).await;
    range.show("bone", 0).await;

    let seen = range.shoot_until(|s| landed(s).is_some()).await;
    assert!(!seen.contains(&Other::Damaged(range.mob)), "{seen:#?}");
    // One that missed lies far behind the shulker.
    assert!(landed(&seen).unwrap().0 < 3.0, "{seen:#?}");
    assert!(!logs::has_line(&["hit ", "shulker"]));

    range.show("feather", 100).await;
    let mob = range.mob;
    range
        .shoot_until(|s| s.contains(&Other::Damaged(mob)))
        .await;
    assert!(logs::has_line(&["hit ", "shulker"]));
    range.instance.shutdown().await;
}

#[tokio::test]
async fn a_list_with_what_is_no_projectile_is_refused_and_the_rest_applies() {
    let dir = tempfile::tempdir().unwrap();
    let mut range = range(&dir.path().join("world"), 3.5).await;
    range.show("feather", 100).await;
    // It shuts, so the rest of the answer applies.
    range.show("clock", 0).await;
    assert!(logs::has_line(&["what a mob turns away refused"]));
    let mob = range.mob;
    range
        .shoot_until(|s| s.contains(&Other::Damaged(mob)))
        .await;
    range.instance.shutdown().await;
}

/// The yaw and the velocity of the first arrow of `seen` that flies back west.
fn thrown_back(seen: &[Other]) -> Option<(f32, (f64, f64, f64))> {
    let arrow = *spawned(seen, "arrow").first()?;
    let velocity = seen.iter().find_map(|o| match o {
        Other::Velocity { id, velocity } if *id == arrow && velocity.0 < 0.0 => Some(*velocity),
        _ => None,
    })?;
    let yaw = seen.iter().find_map(|o| match o {
        Other::Moved { id, rotation, .. } if *id == arrow => {
            let turned = (rotation.0 - 90.0).rem_euclid(360.0);
            (168.0..=192.0).contains(&turned).then_some(turned)
        }
        _ => None,
    })?;
    Some((yaw, velocity))
}

#[tokio::test]
async fn a_mob_that_throws_arrows_back_is_not_hit_and_a_wind_charge_still_hits() {
    let dir = tempfile::tempdir().unwrap();
    let mut range = range(&dir.path().join("world"), 6.5).await;
    range.show("feather", 100).await;
    range.show("stick", 0).await;

    // It has flown a tick when it is thrown back, so only the throw tells its new look: the
    // next of its updates comes after it bounced off Ann.
    shoot(&mut range.ann, AT_THE_FAR_SHULKER, 1100).await;
    let seen = next(&mut range.ann, |s| thrown_back(s).is_some()).await;
    assert!(!seen.contains(&Other::Damaged(range.mob)), "{seen:#?}");
    assert!(!logs::has_line(&["hit ", "shulker"]));
    // Half of the 3 blocks a tick of a full draw.
    let (_, (x, y, z)) = thrown_back(&seen).unwrap();
    let speed = x.hypot(y).hypot(z);
    assert!((1.4..1.6).contains(&speed), "{speed}");

    scene::clear(&range.instance, "Ann");
    scene::give(&range.instance, "Ann", "wind_charge", 1);
    // A scene takes effect after its tick, and she uses it at once.
    ticks_pass(&range.instance, 2).await;
    range
        .ann
        .use_item(InteractionHand::MainHand, AT_THE_FAR_SHULKER, 2)
        .await
        .unwrap();
    let mob = range.mob;
    next(&mut range.ann, |s| s.contains(&Other::Damaged(mob))).await;
    range.instance.shutdown().await;
}
