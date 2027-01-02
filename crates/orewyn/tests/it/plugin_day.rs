//! A day that a plugin runs, as a client sees it.

use crate::common::clock::count_ticks;

use orewyn::instance::Instance;

use crate::common;
use common::plugins;
use common::worlds::join;

use crate::plugin_world_settings::{centred, read_until, time_from};

#[tokio::test]
async fn a_day_that_a_plugin_runs_is_told_once_a_second() {
    let dir = plugins::package_of("orewyn_test_world_settings");
    let config = plugins::config(&dir, "[worlds]\nview-distance = 2\n");
    let instance = Instance::start(&config).await.inspect(count_ticks).unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    read_until(&mut ann, |c| c.border().is_some_and(centred)).await;
    let (mut bob, _) = join(&instance, "Bob").await;

    bob.command("clock run").await.unwrap();
    read_until(&mut bob, |c| c.time_updates().1 > 0.0).await;
    let (game, day) = bob.time().unwrap();
    let told = bob.time_updates().0;
    let (later, moved) = time_from(&mut bob, game + 100).await;
    // Five seconds of the game: one update a second, and the sun moved with the age.
    assert!(
        bob.time_updates().0 - told <= 6,
        "{}",
        bob.time_updates().0 - told
    );
    assert_eq!(moved - day, later - game);
    assert!((bob.time_updates().1 - 1.0).abs() < f32::EPSILON);

    // The client hears at once that the day stands again.
    bob.command("clock stand").await.unwrap();
    read_until(&mut bob, |c| c.time_updates().1 == 0.0).await;
    let (game, day) = bob.time().unwrap();
    assert_eq!(time_from(&mut bob, game + 40).await.1, day);

    instance.shutdown().await;
}
