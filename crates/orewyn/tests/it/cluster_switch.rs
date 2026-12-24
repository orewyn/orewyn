//! A player of a proxy moves between game instances on one connection
//! ([ADR i0268](../../../../docs/adr/i0268-switching-instances.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::time::{Duration, Instant};

use orewyn::tools::testclient::{Joined, Seen, TestClient};

use crate::cluster_messages::{WAIT, cluster_of};
use crate::cluster_play::join;
use crate::common;
use common::lists::{Lists, offline, run};
use common::worlds::{message, seen};

/// The block that only the first game instance has.
const MARK: (i32, i32, i32) = (2, 70, 2);

/// What `/list` tells a player, once it has `wanted` in it or not.
async fn lists(client: &mut TestClient, wanted: &str, present: bool) {
    let started = Instant::now();
    loop {
        let got = run(client, "list").await;
        let said = format!("{got:?}");
        if said.contains("players online") && said.contains(wanted) == present {
            return;
        }
        assert!(started.elapsed() < WAIT, "{said}");
    }
}

/// Runs `/instance` until the client sees `wanted`. A game instance that just
/// started takes no identity for a few seconds, so the first tries may fail.
async fn ask(client: &mut TestClient, name: &str, wanted: impl Fn(&Seen) -> bool) {
    let started = Instant::now();
    loop {
        client.command(&format!("instance {name}")).await.unwrap();
        while let Some(seen) = client.next_seen(Duration::from_secs(2)).await.unwrap() {
            if wanted(&seen) {
                return;
            }
        }
        assert!(started.elapsed() < WAIT, "nothing came of moving to {name}");
    }
}

/// Moves to another game instance and follows the client there.
async fn switch(client: &mut TestClient, name: &str) -> Joined {
    ask(client, name, |seen| *seen == Seen::Reconfigure).await;
    let joined = client.reconfigure().await.unwrap();
    assert!(client.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    joined
}

fn has_mark(client: &TestClient) -> bool {
    client.block_at(MARK.0, MARK.1, MARK.2).unwrap() != 0
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_switches_instances_and_keeps_the_connection() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("switch");
    let extra = offline(&ops, "");
    let (games, proxy) = cluster_of(dir.path(), &[&extra, &extra]).await;
    // `Ann` is an operator, `Bob` stays on the first instance and watches.
    let mut bob = join(proxy.local_addr(), "Bob").await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    let (x, y, z) = MARK;
    run(&mut ann, &format!("setblock {x} {y} {z} minecraft:stone")).await;
    assert!(has_mark(&ann));

    let got = run(&mut ann, "instance game-9").await;
    let unknown = message("There is no instance named game-9 to move to.");
    assert!(got.contains(&unknown), "{got:?}");
    let got = run(&mut ann, "instance game-1").await;
    assert!(
        got.contains(&message("You are already on game-1.")),
        "{got:?}"
    );
    let got = run(&mut bob, "instance game-2").await;
    assert!(
        format!("{got:?}").contains("Unknown or incomplete"),
        "{got:?}"
    );

    switch(&mut ann, "game-2").await;
    assert!(!has_mark(&ann), "a block of the old instance is left");
    lists(&mut bob, "Ann", false).await;
    ann.say("from game-2").await.unwrap();
    assert!(format!("{:?}", seen(&mut ann, 800).await).contains("from game-2"));
    assert!(!format!("{:?}", seen(&mut bob, 800).await).contains("from game-2"));
    lists(&mut ann, "Bob", false).await;

    // And back, to what the first instance has.
    switch(&mut ann, "game-1").await;
    assert!(has_mark(&ann));
    lists(&mut bob, "Ann", true).await;
    ann.say("back again").await.unwrap();
    assert!(format!("{:?}", seen(&mut bob, 800).await).contains("back again"));

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_that_an_instance_refuses_stays_where_they_are() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("switch-refused");
    let extra = offline(&ops, "");
    // Its own lists, without `Ann`: an operator passes the whitelist.
    let nobody = Lists::new("switch-nobody");
    nobody.write("ops.json", "[]");
    let closed = offline(&nobody, "white-list = true\n");
    let (games, proxy) = cluster_of(dir.path(), &[&extra, &closed]).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    seen(&mut ann, 400).await;
    ask(&mut ann, "game-2", |seen| {
        assert_ne!(*seen, Seen::Reconfigure, "a refused player was moved");
        matches!(seen, Seen::Message(text) if text.contains("white-listed"))
    })
    .await;
    lists(&mut ann, "Ann", true).await;
    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}

#[tokio::test]
async fn a_standalone_instance_has_no_instance_command() {
    let ops = Lists::new("switch-standalone");
    let instance = common::start(&offline(&ops, "")).await;
    let mut ann = join(instance.local_addr(), "Ann").await;
    seen(&mut ann, 400).await;
    let got = run(&mut ann, "instance game-2").await;
    let unknown = message("Unknown or incomplete command: instance");
    assert_eq!(got, [unknown]);
    instance.shutdown().await;
}
