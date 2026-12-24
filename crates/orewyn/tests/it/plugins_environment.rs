//! `host:display`: a plugin gives one player their own time, weather and world
//! border, and takes them back (ADR i0519).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::clients::{SCOPES, only, only_in};
use common::packages::packages_of;
use common::plugins;
use common::worlds::{TWO_WORLDS, join};
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::border::MAX_SIZE;

/// The weather events of the next moments, in which the time and border arrive too.
async fn weather(client: &mut TestClient, ms: u64) -> Vec<(u8, f32)> {
    let seen = client.seen_for(Duration::from_millis(ms)).await.unwrap();
    seen.into_iter()
        .filter_map(|s| match s {
            Seen::Weather(event, level) => Some((event, level)),
            _ => None,
        })
        .collect()
}

/// The time of day that the client shows.
fn day(client: &TestClient) -> i64 {
    client.time().unwrap().1
}

/// The centre, width and warning distance of the client's border.
fn border(client: &TestClient) -> (f64, f64, f64, i32) {
    let b = client.border().unwrap();
    (
        b.new_center_x,
        b.new_center_z,
        b.new_size,
        b.warning_blocks.0,
    )
}

const RAIN: [(u8, f32); 3] = [(1, 0.0), (7, 1.0), (8, 0.0)];
const THUNDER: [(u8, f32); 3] = [(1, 0.0), (7, 1.0), (8, 1.0)];
const CLEAR: [(u8, f32); 3] = [(2, 0.0), (7, 0.0), (8, 0.0)];
const WORLD_BORDER: (f64, f64, f64, i32) = (0.0, 0.0, MAX_SIZE, 5);
/// Well above what a world of this test reaches, and below the times set here.
const YOUNG: i64 = 3000;

#[tokio::test]
async fn two_players_see_their_own_time_weather_and_border_until_a_reset() {
    for scope in SCOPES {
        let instance = plugins::start(&only("test:environment", scope), TWO_WORLDS).await;
        let (mut ann, _) = join(&instance, "Ann").await;
        let (mut bob, _) = join(&instance, "Bob").await;
        weather(&mut ann, 300).await;
        weather(&mut bob, 100).await;

        ann.say("night").await.unwrap();
        bob.say("noon").await.unwrap();
        // Longer than a second, so that the world's time comes again.
        assert_eq!(weather(&mut ann, 1500).await, THUNDER, "{scope}");
        assert_eq!(weather(&mut bob, 200).await, RAIN, "{scope}");
        assert_eq!(day(&ann), 18_000, "it stands still, {scope}");
        assert!(
            (6000..6000 + YOUNG).contains(&day(&bob)),
            "it goes on: {} {scope}",
            day(&bob)
        );
        assert_eq!(border(&ann), (8.0, -8.0, 40.0, 10), "{scope}");
        assert_eq!(border(&bob), (0.0, 0.0, 100.0, 3), "{scope}");

        ann.say("reset").await.unwrap();
        bob.say("reset").await.unwrap();
        for client in [&mut ann, &mut bob] {
            assert_eq!(weather(client, 1200).await, CLEAR, "{scope}");
            assert!(day(client) < YOUNG, "{} {scope}", day(client));
            assert_eq!(border(client), WORLD_BORDER, "{scope}");
        }
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn what_a_player_sees_stays_in_another_world() {
    let instance = plugins::start(&only("test:environment", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    weather(&mut ann, 300).await;
    ann.say("night").await.unwrap();
    assert_eq!(weather(&mut ann, 500).await, THUNDER);

    ann.say("arena").await.unwrap();
    let seen = ann.seen_for(Duration::from_millis(1500)).await.unwrap();
    assert!(
        seen.iter()
            .any(|s| matches!(s, Seen::Respawn { dimension, .. } if dimension == "orewyn:arena")),
        "{seen:?}"
    );
    let again = seen.iter().filter(|s| matches!(s, Seen::Weather(..)));
    assert_eq!(again.count(), THUNDER.len(), "sent again: {seen:?}");
    assert_eq!(day(&ann), 18_000);
    assert_eq!(border(&ann), (8.0, -8.0, 40.0, 10));
    instance.shutdown().await;
}

#[tokio::test]
async fn a_players_weather_holds_while_the_worlds_changes_and_a_reset_shows_it() {
    // Only a world with a generator has a sky for weather.
    let packages = packages_of(&["orewyn_test_clients", "orewyn_test_flat"]);
    let config = TWO_WORLDS.replace(
        "[worlds.\"orewyn:lobby\"]\n",
        "[worlds.\"orewyn:lobby\"]\ngenerator = \"test:flat\"\n",
    );
    let instance = plugins::start(&only_in(packages, "test:environment", ""), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    weather(&mut ann, 300).await;
    ann.say("night").await.unwrap();
    assert_eq!(weather(&mut ann, 500).await, THUNDER);

    instance.command("weather rain 1000s");
    assert_eq!(weather(&mut ann, 1500).await, [], "held back");
    ann.say("reset").await.unwrap();
    let got = weather(&mut ann, 1000).await;
    // The world's rain fades in, so it is on and not yet at full strength.
    assert_eq!(got.first(), Some(&(1, 0.0)), "{got:?}");
    assert!(
        got.iter().any(|(e, level)| *e == 7 && *level > 0.0),
        "{got:?}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_border_without_a_width_is_refused() {
    let instance = plugins::start(&only("test:environment", ""), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    ann.seen_for(Duration::from_millis(300)).await.unwrap();
    ann.say("wrong").await.unwrap();
    let seen = ann.seen_for(Duration::from_millis(500)).await.unwrap();
    assert!(
        seen.iter()
            .any(|s| matches!(s, Seen::Message(m) if m.contains("width of 1 to"))),
        "{seen:?}"
    );
    assert_eq!(border(&ann), WORLD_BORDER);
    instance.shutdown().await;
}
