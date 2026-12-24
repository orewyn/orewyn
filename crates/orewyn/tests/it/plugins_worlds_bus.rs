//! World scope: the bus and temporary worlds.

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use std::time::Duration;

use common::plugins::{self, stage, world};
use common::worlds::{TWO_WORLDS, WORLD_SCOPE, join, respawn, seen};

const ARENA: (f64, f64, f64) = (0.5, 100.0, 0.5);

#[tokio::test]
async fn bus_messages_arrive_at_the_next_tick_from_the_sending_world() {
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world("test:world-bus", "extension", &["world"], ""),
            world("test:world-mover-arena", "extension", &[], ""),
        ],
    )])
    .set("test:world-bus", WORLD_SCOPE);
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    // Bob goes to the arena; Ann joins the lobby, which tells the arena copy by the bus.
    let (mut bob, _) = join(&instance, "Bob").await;
    let first = seen(&mut bob, 900).await;
    assert_eq!(
        first.first(),
        Some(&respawn("orewyn:arena", ARENA)),
        "{first:?}"
    );
    let (_ann, _) = join(&instance, "Ann").await;
    let got = seen(&mut bob, 900).await;
    let text = got.iter().find_map(|s| match s {
        orewyn::tools::testclient::Seen::Message(t) if t.starts_with("bus from") => Some(t.clone()),
        _ => None,
    });
    let text = text.unwrap_or_else(|| panic!("no bus message in {got:?}"));
    assert!(
        text.starts_with("bus from orewyn:lobby seq ") && text.ends_with("join in orewyn:lobby"),
        "{text}"
    );
    instance.shutdown().await;
}

#[tokio::test]
async fn a_match_maker_puts_two_players_in_a_temporary_world_that_unloads_when_both_leave() {
    common::logs::capture();
    let dir = stage(&[(
        "orewyn_test_worlds",
        &[
            world("test:world-matchmaker", "extension", &[], ""),
            world("test:world-counter", "extension", &["world"], ""),
        ],
    )])
    .set(
        "test:world-counter",
        "scope = \"world\"\nworlds = [\"orewyn:lobby\", \"test:match-*\"]",
    )
    .set(
        "test:world-matchmaker",
        "worlds = [\"orewyn:lobby\", \"test:match-*\"]",
    );
    let instance = plugins::start(&dir, TWO_WORLDS).await;
    let (mut ann, _) = join(&instance, "Ann").await;
    let (mut bob, _) = join(&instance, "Bob").await;
    let spawn = (0.5, 64.0, 0.5);
    let a = seen(&mut ann, 1200).await;
    let b = seen(&mut bob, 1200).await;
    assert!(a.contains(&respawn("test:match-1", spawn)), "{a:?} {b:?}");
    assert!(b.contains(&respawn("test:match-1", spawn)), "{b:?}");
    let in_match = |s: &[orewyn::tools::testclient::Seen]| {
        s.iter().any(|m| matches!(m, orewyn::tools::testclient::Seen::Message(t) if t.ends_with("have entered test:match-1")))
    };
    assert!(
        in_match(&a) && in_match(&b),
        "a copy started in the match world: {a:?} {b:?}"
    );
    drop(ann);
    drop(bob);
    for _ in 0..40 {
        if common::logs::has_line(&["world unloaded", "test:match-1"]) {
            instance.shutdown().await;
            return;
        }
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    panic!("the match world did not unload");
}
