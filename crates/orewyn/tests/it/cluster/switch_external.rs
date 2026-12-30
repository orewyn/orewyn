//! A player of a proxy moves between a game instance and an external one on
//! one connection
//! ([ADR-0298](../../../../docs/adr/ADR-0298-switching-to-external-instances.md)).

use crate::common::clock::hurry;
use orewyn::tools::testclient::Seen;
use orewyn::tools::testclient::auth::offline_uuid;

use super::external::{at, external, proxy};
use super::play::join;
use super::switch::{ask, switch};
use crate::common::answers::heard;
use crate::common::clients::only;
use crate::common::lists::{Lists, offline, told};
use crate::common::plugins::start;
use crate::common::worlds::{nothing_for, seen};

/// The scenario of the milestone: an operator of the proxy moves from a game
/// instance to an external one, on to another refusal and back, on one
/// connection.
#[tokio::test(flavor = "multi_thread")]
async fn a_player_switches_to_an_external_instance_and_back() {
    hurry();
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("external-switch");
    let lobby = external(&offline(&ops, "")).await;
    let online = external(&ops.toml()).await;
    let externals = [
        ("lobby", at(lobby.local_addr())),
        ("online", at(online.local_addr())),
    ];
    let (_package, games, proxy) = proxy(dir.path(), &ops, &externals, "").await;
    let front = proxy.local_addr();
    // `Ann` is an operator of every instance and of the proxy, `Lou` of none
    // and starts on the external instance.
    let mut ann = join(front, "Ann").await;
    let mut lou = join(front, "Lou").await;
    seen(&mut ann, 400).await;
    seen(&mut lou, 400).await;

    switch(&mut ann, "instance lobby").await;
    // The proxy adds the command to the tree of the external instance.
    let listed = ann
        .command_tree()
        .iter()
        .any(|n| n.starts_with("instance "));
    assert!(listed, "{:?}", ann.command_tree());
    let got = format!("{:?}", told(&mut ann, "list", "players online").await);
    assert!(got.contains("Lou"), "{got}");
    ann.say("hello from a game instance").await.unwrap();
    heard(&mut lou, "hello from a game instance").await;

    // The proxy says why an operator stays.
    for (command, why) in [
        ("instance lobby", "You are already on lobby."),
        (
            "instance game-9",
            "There is no instance named game-9 to move to.",
        ),
        ("instance online", "Cannot join the instance online."),
    ] {
        ask(&mut ann, command, |seen| {
            assert_ne!(*seen, Seen::Reconfigure, "moved by `{command}`");
            format!("{seen:?}").contains(why)
        })
        .await;
    }
    // Anyone else's command is the external instance's to answer.
    let got = format!(
        "{:?}",
        told(&mut lou, "instance game-1", "Unknown or incomplete").await
    );
    assert!(got.contains("Unknown or incomplete"), "{got}");

    switch(&mut ann, "instance game-1").await;
    let got = format!("{:?}", told(&mut ann, "list", "players online").await);
    assert!(got.contains("Ann") && !got.contains("Lou"), "{got}");
    ann.say("back again").await.unwrap();
    heard(&mut ann, "back again").await;
    nothing_for(&mut lou, 400, |s| format!("{s:?}").contains("back again")).await;

    // And once more, so that nothing of the first visit is left behind.
    switch(&mut ann, "instance lobby").await;
    let got = format!("{:?}", told(&mut ann, "list", "players online").await);
    assert!(got.contains("Lou"), "{got}");

    proxy.shutdown().await;
    for instance in games.into_iter().chain([lobby, online]) {
        instance.shutdown().await;
    }
}

/// A plugin of the external instance moves a player, who is no operator, with a
/// `Connect` on `bungeecord:main`
/// ([ADR-0484](../../../../docs/adr/ADR-0484-moves-on-the-bungeecord-channel.md)).
#[tokio::test(flavor = "multi_thread")]
async fn a_plugin_of_an_external_instance_moves_a_player() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("external-connect");
    let package = only("test:payloads");
    let lobby = start(&package, &ops.toml()).await;
    let externals = [("lobby", at(lobby.local_addr()))];
    let (_package, games, proxy) = proxy(dir.path(), &ops, &externals, "").await;
    let mut lou = join(proxy.local_addr(), "Lou").await;
    seen(&mut lou, 400).await;

    ask(&mut lou, "connect game-9", |seen| {
        format!("{seen:?}").contains("There is no instance named game-9 to move to.")
    })
    .await;
    switch(&mut lou, "connect game-1").await;
    let got = format!("{:?}", told(&mut lou, "list", "players online").await);
    assert!(got.contains("Lou"), "{got}");

    proxy.shutdown().await;
    for instance in games.into_iter().chain([lobby]) {
        instance.shutdown().await;
    }
}

/// A proxy with `instance` turned off takes no such line from its operator
/// ([ADR-3425](../../../../docs/adr/ADR-3425-any-command-can-be-turned-off.md)).
#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_without_instance_leaves_the_line_to_the_external_instance() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("external-off");
    let lobby = external(&offline(&ops, "")).await;
    let externals = [("lobby", at(lobby.local_addr()))];
    let off = "commands.disabled = [\"instance\"]\n";
    // `to_lobby` starts on the external instance, as an operator of the proxy.
    let id = offline_uuid("to_lobby");
    let listed = format!(r#"[{{"uuid":"{id}","name":"to_lobby","level":4}}]"#);
    ops.write("ops.json", &listed);
    let (_package, games, proxy) = proxy(dir.path(), &ops, &externals, off).await;
    let mut player = join(proxy.local_addr(), "to_lobby").await;
    seen(&mut player, 400).await;

    let got = told(&mut player, "instance game-1", "Unknown or incomplete").await;
    let got = format!("{got:?}");
    assert!(got.contains("Unknown or incomplete"), "{got}");
    let listed = player.command_tree().iter();
    let listed: Vec<_> = listed.filter(|n| n.starts_with("instance ")).collect();
    assert!(listed.is_empty(), "{listed:?}");

    proxy.shutdown().await;
    for instance in games.into_iter().chain([lobby]) {
        instance.shutdown().await;
    }
}
