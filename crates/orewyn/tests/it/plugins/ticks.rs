//! A plugin freezes, steps, speeds up and sprints the ticks, and the client hears of it.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::plugins;
use common::worlds::join;
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};

/// What `/ticking` answers: the game time, and the rest of the line.
async fn ticking(client: &mut TestClient) -> (u64, String) {
    client.command("ticking").await.unwrap();
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    loop {
        assert!(tokio::time::Instant::now() < until, "no answer");
        if let Some(Seen::Message(m)) = client.next_seen(Duration::from_millis(100)).await.unwrap()
            && let Some((_, answer)) = m.split_once("ticking ")
        {
            let answer: String = answer.chars().take_while(|c| *c != '"').collect();
            let (time, set) = answer.split_once(' ').unwrap();
            return (time.parse().unwrap(), set.to_owned());
        }
    }
}

/// Reads until the client has what `done` looks for.
async fn read_until(client: &mut TestClient, done: impl Fn(&TestClient) -> bool) {
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    while !done(client) {
        client.next_seen(Duration::from_millis(100)).await.unwrap();
        assert!(
            tokio::time::Instant::now() < until,
            "the client never had it"
        );
    }
}

/// Lets the instance tick for a while and returns what `/ticking` answers after it.
async fn later(client: &mut TestClient) -> (u64, String) {
    client.seen_for(Duration::from_millis(500)).await.unwrap();
    ticking(client).await
}

#[tokio::test]
async fn a_plugin_freezes_steps_and_unfreezes_a_world() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_ticks");
    let config = plugins::config(&dir, "[worlds]\nview-distance = 2\n");
    let instance = Instance::start(&config).await.unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    assert_eq!(ticking(&mut ann).await.1, "20 false 0 0");
    assert_eq!(ann.ticking(), None);

    ann.command("hold").await.unwrap();
    read_until(&mut ann, |c| c.ticking() == Some((20.0, true))).await;
    let (frozen_at, set) = later(&mut ann).await;
    assert_eq!(set, "20 true 0 0");
    assert_eq!(later(&mut ann).await.0, frozen_at, "the world time moved");

    // One who joins a frozen instance hears of it.
    let (mut bob, _) = join(&instance, "Bob").await;
    read_until(&mut bob, |c| c.ticking() == Some((20.0, true))).await;

    ann.command("walk 5").await.unwrap();
    read_until(&mut ann, |c| c.step() == Some(5)).await;
    let (stepped, set) = later(&mut ann).await;
    assert_eq!((stepped, set.as_str()), (frozen_at + 5, "20 true 0 0"));

    ann.command("release").await.unwrap();
    read_until(&mut ann, |c| c.ticking() == Some((20.0, false))).await;
    let (thawed, set) = later(&mut ann).await;
    assert_eq!(set, "20 false 0 0");
    assert!(thawed > stepped, "the world time stands after the release");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_slows_the_ticks_and_sprints_past_the_rate() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_ticks");
    let config = plugins::config(&dir, "[worlds]\nview-distance = 2\n");
    let instance = Instance::start(&config).await.unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;

    ann.command("pace 0").await.unwrap();
    ann.command("pace 2").await.unwrap();
    read_until(&mut ann, |c| c.ticking() == Some((2.0, false))).await;
    let (before, set) = ticking(&mut ann).await;
    assert_eq!(set, "2 false 0 0");
    // Two ticks a second: a few, and far fewer than the ten of the normal rate.
    let (slow, _) = later(&mut ann).await;
    assert!(slow - before <= 6, "{} ticks passed", slow - before);

    // At this rate the sprint alone would take 100 seconds.
    ann.command("dash 200").await.unwrap();
    let until = tokio::time::Instant::now() + Duration::from_secs(20);
    loop {
        // Not at once: a player who floods commands is kicked.
        let (time, set) = later(&mut ann).await;
        if set == "2 false 0 0" && time >= slow + 200 {
            break;
        }
        assert!(tokio::time::Instant::now() < until, "{time} {set}");
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_unfreezes_a_game_that_sprints() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_ticks");
    let config = plugins::config(&dir, "[worlds]\nview-distance = 2\n");
    let instance = Instance::start(&config).await.unwrap();
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.command("hold").await.unwrap();
    read_until(&mut ann, |c| c.ticking() == Some((20.0, true))).await;

    // Far more ticks than the test lasts.
    ann.command("dash 2000000000").await.unwrap();
    ann.command("release").await.unwrap();
    let (_, set) = later(&mut ann).await;
    let left = set.strip_prefix("20 false 0 ").unwrap();
    assert_ne!(left, "0", "the unfreeze ended the sprint");
    ann.command("dash 0").await.unwrap();
    instance.shutdown().await;
}
