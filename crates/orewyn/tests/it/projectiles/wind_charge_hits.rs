//! A player who hits a wind charge in flight sends it the way they look (issue #3107).

use crate::common::plugins::patient;
use crate::common::scene;
use std::time::Duration;

use orewyn::instance::Instance;
use orewyn::tools::testclient::{Fought, TestClient};

use crate::common::building::{joined, plain, providers, world};
use crate::common::clock::{InGame, count_ticks};
use crate::common::worlds::until;
use crate::death::spawned;
use crate::projectiles::throw;

/// Towards positive x, where Bob stands.
const EAST: f32 = -90.0;
/// Straight up, as a pitch.
const UP: f32 = -90.0;

/// Ann with a wind charge and Bob 9 blocks to the east, in a world with ticks long enough
/// for a hit to fall into the one that it is meant for.
async fn pair() -> (Instance, TestClient, TestClient) {
    let mut config = plain(&(scene::line() + &world("survival", 0.5, None)));
    patient(&mut config);
    config.tick_length = Duration::from_millis(250);
    let instance = Instance::start_full(&config, Vec::new(), None, &providers("stone"))
        .await
        .inspect(count_ticks)
        .expect("instance starts");
    let mut ann = joined(&instance, "Ann").await;
    let mut bob = joined(&instance, "Bob").await;
    ann.move_to(0.5, 63.0, 0.5).await.unwrap();
    bob.move_to(9.5, 63.0, 0.5).await.unwrap();
    scene::stack(&instance, "Ann", "wind_charge");
    (instance, ann, bob)
}

#[tokio::test]
async fn a_hit_sends_a_wind_charge_the_way_the_player_looks() {
    let (instance, mut ann, mut bob) = pair().await;
    // Ann throws as soon as the charge that she was given is in her hand.
    let thrown = async |bob: &mut TestClient, _| {
        throw(&mut ann, (EAST, 0.0), 1).await;
        bob.others_in(Duration::from_millis(50)).await
    };
    let came = until(&mut bob, thrown, |got| spawned(got).is_some()).await;
    let id = spawned(&came).expect("the charge comes into view");
    bob.look(EAST, UP).await.unwrap();
    // It cannot be turned at first, and reaches Bob a tick or two after it can.
    let hit = async |bob: &mut TestClient, _| {
        bob.attack(id).await?;
        bob.fought_in(Duration::from_millis(50)).await
    };
    let turned = |got: &[Fought]| {
        got.iter().any(|f| {
            matches!(f, Fought::Velocity { id: of, velocity: (x, y, _) }
                if *of == id && *y > 0.9 && x.abs() < 0.1)
        })
    };
    let got = until(&mut bob, hit, turned).await;
    assert!(turned(&got), "{got:?}");
    let hurt = got
        .iter()
        .any(|f| matches!(f, Fought::Health(h) if *h < 20.0));
    assert!(!hurt, "{got:?}");
    instance.shutdown().await;
}
