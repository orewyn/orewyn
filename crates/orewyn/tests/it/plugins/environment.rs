//! `host:display`: a plugin gives one player their own time, weather and world
//! border, and takes them back (ADR-0366).

use crate::common;
use crate::common::scene;

use common::clients::{only, only_in};
use common::packages::packages_of;
use common::plugins;
use common::worlds::{TWO_WORLDS, join, round_trip, seen_for_ticks, seen_until};
use orewyn::instance::Instance;
use orewyn::tools::testclient::{Seen, TestClient};
use orewyn_shared::world::border::MAX_SIZE;

/// The weather events in what the client saw.
fn weather(seen: &[Seen]) -> Vec<(u8, f32)> {
    seen.iter()
        .filter_map(|s| match s {
            Seen::Weather(event, level) => Some((*event, *level)),
            _ => None,
        })
        .collect()
}

/// What the client sees until it has `count` weather events and `holds`, and in the ticks
/// after that, which are over a second: the world's time comes again in them.
async fn shown(
    instance: &Instance,
    client: &mut TestClient,
    count: usize,
    holds: impl Fn(&TestClient) -> bool,
) -> Vec<Seen> {
    let done = |c: &TestClient, got: &[Seen]| weather(got).len() >= count && holds(c);
    let mut got = seen_until(client, done).await;
    got.extend(seen_for_ticks(instance, client, 25).await);
    got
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
    let instance = plugins::start(&scene::add(only("test:environment")), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    round_trip(&mut ann, "Ann").await;
    round_trip(&mut bob, "Bob").await;

    ann.say("night").await.unwrap();
    bob.say("noon").await.unwrap();
    let night = (8.0, -8.0, 40.0, 10);
    let noon = (0.0, 0.0, 100.0, 3);
    let got = shown(&instance, &mut ann, 3, |c| border(c) == night).await;
    assert_eq!(weather(&got), THUNDER);
    let got = shown(&instance, &mut bob, 3, |c| border(c) == noon).await;
    assert_eq!(weather(&got), RAIN);
    assert_eq!(day(&ann), 18_000, "it stands still");
    assert!(
        (6000..6000 + YOUNG).contains(&day(&bob)),
        "it goes on: {}",
        day(&bob)
    );
    assert_eq!(border(&ann), night);
    assert_eq!(border(&bob), noon);

    ann.say("reset").await.unwrap();
    bob.say("reset").await.unwrap();
    for client in [&mut ann, &mut bob] {
        let reset = |c: &TestClient| day(c) < YOUNG && border(c) == WORLD_BORDER;
        let got = shown(&instance, client, 3, reset).await;
        assert_eq!(weather(&got), CLEAR);
        assert!(day(client) < YOUNG, "{}", day(client));
        assert_eq!(border(client), WORLD_BORDER);
    }
    instance.shutdown().await;
}

#[tokio::test]
async fn what_a_player_sees_stays_in_another_world() {
    let instance = plugins::start(&scene::add(only("test:environment")), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    round_trip(&mut ann, "Ann").await;
    ann.say("night").await.unwrap();
    let night = |c: &TestClient| day(c) == 18_000 && border(c) == (8.0, -8.0, 40.0, 10);
    let got = shown(&instance, &mut ann, 3, night).await;
    assert_eq!(weather(&got), THUNDER);

    ann.say("arena").await.unwrap();
    let arrived =
        |s: &Seen| matches!(s, Seen::Respawn { dimension, .. } if dimension == "orewyn:arena");
    let mut seen = seen_until(&mut ann, |_, got| got.iter().any(arrived)).await;
    seen.extend(shown(&instance, &mut ann, 0, night).await);
    assert!(seen.iter().any(arrived), "{seen:?}");
    assert_eq!(weather(&seen).len(), THUNDER.len(), "sent again: {seen:?}");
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
    let instance =
        plugins::start(&scene::add(only_in(packages, "test:environment")), &config).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    round_trip(&mut ann, "Ann").await;
    ann.say("night").await.unwrap();
    let got = shown(&instance, &mut ann, 3, |_| true).await;
    assert_eq!(weather(&got), THUNDER);

    scene::weather(&scene::In(&instance, "orewyn:lobby"), "rain");
    let got = seen_for_ticks(&instance, &mut ann, 30).await;
    assert_eq!(weather(&got), [], "held back");
    ann.say("reset").await.unwrap();
    let rains = |got: &[(u8, f32)]| got.iter().any(|(e, level)| *e == 7 && *level > 0.0);
    let got = weather(&seen_until(&mut ann, |_, got| rains(&weather(got))).await);
    // The world's rain fades in, so it is on and not yet at full strength.
    assert_eq!(got.first(), Some(&(1, 0.0)), "{got:?}");
    assert!(rains(&got), "{got:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_border_without_a_width_is_refused() {
    let instance = plugins::start(&scene::add(only("test:environment")), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    round_trip(&mut ann, "Ann").await;
    ann.say("wrong").await.unwrap();
    let refused = |s: &Seen| matches!(s, Seen::Message(m) if m.contains("width of 1 to"));
    let seen = seen_until(&mut ann, |_, got| got.iter().any(refused)).await;
    assert!(seen.iter().any(refused), "{seen:?}");
    seen_for_ticks(&instance, &mut ann, 10).await;
    assert_eq!(border(&ann), WORLD_BORDER);
    instance.shutdown().await;
}
