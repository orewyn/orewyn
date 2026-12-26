//! A plugin sets the time, weather, difficulty, rules, border and spawn of a match world, and
//! another hears of it; the other worlds keep theirs.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use std::time::Duration;

use crate::common;

use common::plugins;
use common::worlds::{join, next_seen};
use orewyn::instance::Instance;
use orewyn::protocol::generated::play::clientbound::InitializeBorder;
use orewyn::tools::testclient::{Seen, TestClient};

/// Whether the border has the centre that the plugin gives the match world.
fn centred(border: &InitializeBorder) -> bool {
    (border.new_center_x - 8.0).abs() < 0.001 && (border.new_center_z + 8.0).abs() < 0.001
}

/// Reads until a message holds each part.
async fn expect_messages(client: &mut TestClient, parts: &[&str]) {
    let mut missing = parts.to_vec();
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    while !missing.is_empty() {
        if let Some(Seen::Message(m)) = client.next_seen(Duration::from_millis(500)).await.unwrap()
        {
            missing.retain(|part| !m.contains(part));
        }
        assert!(
            tokio::time::Instant::now() < until,
            "no message {missing:?}"
        );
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

#[tokio::test]
async fn a_match_world_has_settings_of_its_own_and_loses_them_when_it_unloads() {
    common::logs::capture();
    let dir = plugins::package_of("orewyn_test_world_settings");
    let config = plugins::config(
        &dir,
        "[worlds]\nview-distance = 2\n[worlds.\"orewyn:lobby\"]\n",
    );
    let instance = Instance::start(&config).await.unwrap();

    let (mut ann, _) = join(&instance, "Ann").await;
    expect_messages(
        &mut ann,
        &[
            "changed test:match Time",
            "changed test:match Border",
            "changed test:match Spawn",
        ],
    )
    .await;
    // Noon that stands still, and a border that shrinks around its new centre.
    read_until(&mut ann, |c| {
        c.time().is_some_and(|(_, day)| day == 6000) && c.border().is_some_and(centred)
    })
    .await;
    let border = ann.border().unwrap();
    assert!((border.new_size - 20.0).abs() < 0.001);
    assert!(border.old_size > 20.0);

    // The lobby keeps its own.
    let (mut bob, _) = join(&instance, "Bob").await;
    expect_messages(
        &mut bob,
        &[
            "read 6000 Rain Hard false -8 20 40",
            "Invalid boolean",
            "refused: a border is 1 to",
        ],
    )
    .await;
    // The time may come after the plugin's messages.
    read_until(&mut bob, |c| c.time().is_some()).await;
    assert!(bob.time().is_some_and(|(_, day)| day != 6000));
    assert!(bob.border().is_none_or(|b| b.new_size > 1_000_000.0));

    // The third player unloads the match world, so the fourth gets a new one, with the
    // settings that the plugin gives it and none left over.
    let (mut cat, _) = join(&instance, "Cat").await;
    // Creative, which the plugin made the mode of new players while Bob was here.
    let until = tokio::time::Instant::now() + Duration::from_secs(10);
    while !matches!(next_seen(&mut cat).await, Seen::GameMode(1)) {
        assert!(tokio::time::Instant::now() < until, "Cat never got it");
    }
    read_until(&mut ann, |c| {
        c.border().is_some_and(|b| b.new_size > 1_000_000.0)
    })
    .await;
    let (mut dan, _) = join(&instance, "Dan").await;
    read_until(&mut dan, |c| c.border().is_some_and(centred)).await;
    assert!(
        dan.border().unwrap().old_size > 90.0,
        "the old border was kept"
    );

    instance.shutdown().await;
}
