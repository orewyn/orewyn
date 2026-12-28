//! A player of a proxy moves between a game instance and an external one on
//! one connection
//! ([ADR-0298](../../../../docs/adr/ADR-0298-switching-to-external-instances.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn::tools::testclient::Seen;

use super::external::{at, external, proxy};
use super::play::join;
use super::switch::{ask, switch};
use crate::common::clients::only;
use crate::common::lists::{Lists, offline, run};
use crate::common::plugins::start;
use crate::common::worlds::seen;

/// The scenario of the milestone: an operator of the proxy moves from a game
/// instance to an external one, on to another refusal and back, on one
/// connection.
#[tokio::test(flavor = "multi_thread")]
async fn a_player_switches_to_an_external_instance_and_back() {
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
    let got = format!("{:?}", run(&mut ann, "list").await);
    assert!(got.contains("Lou"), "{got}");
    ann.say("hello from a game instance").await.unwrap();
    let heard = format!("{:?}", seen(&mut lou, 800).await);
    assert!(heard.contains("hello from a game instance"), "{heard}");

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
    let got = format!("{:?}", run(&mut lou, "instance game-1").await);
    assert!(got.contains("Unknown or incomplete"), "{got}");

    switch(&mut ann, "instance game-1").await;
    let got = format!("{:?}", run(&mut ann, "list").await);
    assert!(got.contains("Ann") && !got.contains("Lou"), "{got}");
    ann.say("back again").await.unwrap();
    assert!(format!("{:?}", seen(&mut ann, 800).await).contains("back again"));
    assert!(!format!("{:?}", seen(&mut lou, 400).await).contains("back again"));

    // And once more, so that nothing of the first visit is left behind.
    switch(&mut ann, "instance lobby").await;
    let got = format!("{:?}", run(&mut ann, "list").await);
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
    let got = format!("{:?}", run(&mut lou, "list").await);
    assert!(got.contains("Lou"), "{got}");

    proxy.shutdown().await;
    for instance in games.into_iter().chain([lobby]) {
        instance.shutdown().await;
    }
}
