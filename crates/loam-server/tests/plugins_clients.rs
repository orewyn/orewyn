//! `host:clients`: a plugin kicks a player, sets one back, and changes the
//! game mode and abilities (milestone 0.0.10).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

mod common;

use std::time::Duration;

use common::plugins::{self, Dir};
use common::worlds::{TWO_WORLDS, join, seen};
use loam_testclient::Seen;

const ALL: [&str; 3] = ["test:kicker", "test:setback", "test:creative"];

/// The test package with only `on` turned on.
fn only(on: &str) -> Dir {
    ALL.iter()
        .fold(plugins::example_of("loam_test_clients"), |d, id| {
            d.toggle(id, *id == on)
        })
}

#[tokio::test]
async fn a_plugin_kicks_a_player_in_play_with_a_reason() {
    let instance = plugins::start(&only("test:kicker"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = ann.next_seen(Duration::from_secs(1)).await.unwrap();
    assert_eq!(
        got,
        Some(Seen::Disconnected(
            "Flying is not enabled on this server".into()
        ))
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_setback_teleports_and_moves_before_the_confirmation_are_dropped() {
    let instance = plugins::start(&only("test:setback"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = vec![
        ann.next_seen(Duration::from_secs(1))
            .await
            .unwrap()
            .unwrap(),
    ];
    let Some(Seen::Teleport {
        id,
        position,
        rotation,
    }) = got.first().cloned()
    else {
        panic!("no teleport in {got:?}");
    };
    assert_eq!((position, rotation), ((3.5, 70.0, -2.5), (90.0, 10.0)));
    // A move that was in flight: the edge drops it, so the position that
    // the plugin reads a second after the setback is still the target.
    ann.move_to(100.0, 64.0, 100.0).await.unwrap();
    tokio::time::sleep(Duration::from_millis(200)).await;
    ann.confirm_teleport(id, position).await.unwrap();
    assert_eq!(
        seen(&mut ann, 1500).await,
        [Seen::Message("at 3.5 70 -2.5".into())]
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_plugin_sets_creative_and_reads_the_game_mode_and_abilities_back() {
    let instance = plugins::start(&only("test:creative"), TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let got = seen(&mut ann, 1000).await;
    assert_eq!(
        got,
        [
            Seen::GameMode(1),
            Seen::Abilities {
                may_fly: true,
                flying: false,
                instabuild: true,
                fly_speed: 0.05,
            },
            Seen::Message("creative, instabuild true".into()),
        ]
    );
    instance.shutdown().await;
}
