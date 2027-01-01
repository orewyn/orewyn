//! A player of a proxy moves between game instances on one connection
//! ([ADR-0294](../../../../docs/adr/ADR-0294-switching-instances.md)).

use crate::common::clock;
use crate::common::scene;
use std::time::Duration;

use orewyn::tools::testclient::{Joined, Seen, TestClient};

use super::messages::{WAIT, cluster_with};
use super::play::join;
use crate::common;
use common::answers::heard;
use common::building::passes;
use common::lists::{Lists, offline, run, told};
use common::packages::package_of;
use common::worlds::{message, nothing_for, seen};

/// The block that only the first game instance has.
pub(super) const MARK: (i32, i32, i32) = (2, 70, 2);

/// What `/list` tells a player, once it has `wanted` in it or not.
async fn lists(client: &mut TestClient, wanted: &str, present: bool) {
    let started = clock::now();
    loop {
        let got = run(client, "list").await;
        let said = format!("{got:?}");
        if said.contains("players online") && said.contains(wanted) == present {
            return;
        }
        assert!(clock::since(started) < WAIT, "{said}");
    }
}

/// Runs a command that moves the player until the client sees `wanted`. A game
/// instance that just started takes no identity for a few seconds, so the first
/// tries may fail.
pub(super) async fn ask(client: &mut TestClient, command: &str, wanted: impl Fn(&Seen) -> bool) {
    let started = clock::now();
    loop {
        client.command(command).await.unwrap();
        while let Some(seen) = client.next_seen(Duration::from_secs(2)).await.unwrap() {
            if wanted(&seen) {
                return;
            }
        }
        assert!(clock::since(started) < WAIT, "nothing came of `{command}`");
    }
}

/// Moves to another game instance and follows the client there.
pub(super) async fn switch(client: &mut TestClient, command: &str) -> Joined {
    ask(client, command, |seen| *seen == Seen::Reconfigure).await;
    let joined = client.reconfigure().await.unwrap();
    assert!(client.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    joined
}

pub(super) fn has_mark(client: &TestClient) -> bool {
    client.block_at(MARK.0, MARK.1, MARK.2).unwrap() != 0
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_switches_instances_and_keeps_the_connection() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("switch");
    let extra = offline(&ops, &scene::line());
    let (games, proxy) = cluster_with(dir.path(), &[&extra, &extra], &ops.toml()).await;
    // `Ann` is an operator, `Bob` stays on the first instance and watches.
    let mut bob = join(proxy.local_addr(), "Bob").await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    let (x, y, z) = MARK;
    let set = format!("scene fill orewyn:world {x} {y} {z} {x} {y} {z} minecraft:stone");
    ann.command(&set).await.unwrap();
    passes(&mut ann, [x, y, z], "stone").await;

    let got = told(&mut ann, "instance game-9", "no instance named").await;
    let unknown = message("There is no instance named game-9 to move to.");
    assert!(got.contains(&unknown), "{got:?}");
    let got = told(&mut ann, "instance game-1", "already on").await;
    assert!(
        got.contains(&message("You are already on game-1.")),
        "{got:?}"
    );
    let got = told(&mut bob, "instance game-2", "Unknown or incomplete").await;
    assert!(
        format!("{got:?}").contains("Unknown or incomplete"),
        "{got:?}"
    );

    switch(&mut ann, "instance game-2").await;
    assert!(!has_mark(&ann), "a block of the old instance is left");
    lists(&mut bob, "Ann", false).await;
    ann.say("from game-2").await.unwrap();
    heard(&mut ann, "from game-2").await;
    nothing_for(&mut bob, 800, |s| format!("{s:?}").contains("from game-2")).await;
    lists(&mut ann, "Bob", false).await;

    // And back, to what the first instance has.
    switch(&mut ann, "instance game-1").await;
    assert!(has_mark(&ann));
    lists(&mut bob, "Ann", true).await;
    ann.say("back again").await.unwrap();
    heard(&mut bob, "back again").await;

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
    let (games, proxy) = cluster_with(dir.path(), &[&extra, &closed], &ops.toml()).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    seen(&mut ann, 400).await;
    ask(&mut ann, "instance game-2", |seen| {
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

/// The scenario of the milestone: a plugin moves a player to a second game
/// instance and back, and each gets the cookie that the other one stored.
#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_moves_a_player_with_their_cookies_there_and_back() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("switch-plugin");
    let package = package_of("orewyn_test_ferry");
    let plugins = format!(
        "plugins = {{ dir = {:?}, cache-dir = \"\", approve-all-permissions = true }}\n",
        package.path.display().to_string()
    );
    let extra = offline(&ops, &plugins);
    let (games, proxy) = cluster_with(dir.path(), &[&extra, &extra], &ops.toml()).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    seen(&mut ann, 400).await;
    let got = told(&mut ann, "brought", "brought [").await;
    assert!(got.contains(&message("brought []")), "{got:?}");

    let got = told(&mut ann, "hop Game_2", "instance name").await;
    let got = format!("{got:?}");
    assert!(got.contains("is not an instance name"), "{got}");
    let got = told(&mut ann, "hop game-9", "no instance named").await;
    let unknown = message("There is no instance named game-9 to move to.");
    assert!(got.contains(&unknown), "{got:?}");

    for name in ["game-2", "game-1"] {
        switch(&mut ann, &format!("hop {name}")).await;
        let got = told(&mut ann, "brought", "brought [").await;
        let brought = message(&format!("brought [{name}]"));
        assert!(got.contains(&brought), "{got:?}");
    }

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
    let got = told(&mut ann, "instance game-2", "Unknown or incomplete").await;
    let unknown = message("Unknown or incomplete command: instance");
    assert_eq!(got, [unknown]);
    nothing_for(&mut ann, 800, |_| true).await;
    instance.shutdown().await;
}
