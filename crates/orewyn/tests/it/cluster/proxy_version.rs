//! `/proxy-version` is the proxy's: it lists it and answers it with what it runs,
//! on every instance that its player is on
//! ([ADR-3426](../../../../docs/adr/ADR-3426-the-proxy-provides-the-proxy-version-command.md)).

use orewyn::tools::testclient::{Seen, TestClient};

use super::external::{at, external, proxy};
use super::play::join;
use super::switch::switch;
use crate::common::lists::{Lists, offline, told};
use crate::common::logs;
use crate::common::worlds::message;
use crate::common::{clock, start};

/// The three lines of the proxy, whose commit is the one of this checkout.
async fn answered(client: &mut TestClient) {
    let mut got = told(client, "proxy-version", "Orewyn commit").await;
    got.retain(|s| matches!(s, Seen::Message(_)));
    let version = format!("Orewyn version: {}", env!("CARGO_PKG_VERSION"));
    assert_eq!(got.len(), 3, "{got:?}");
    assert_eq!(got[0], message("Minecraft version: 26.4.1"));
    assert_eq!(got[1], message(&version));
    assert!(
        format!("{:?}", got[2]).contains("Orewyn commit: "),
        "{got:?}"
    );
}

fn listed(client: &TestClient) -> bool {
    client.command_tree().iter().any(|n| n == "proxy-version")
}

#[tokio::test(flavor = "multi_thread")]
async fn the_proxy_answers_any_player_on_every_instance() {
    logs::capture();
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("proxy-version");
    let lobby = external(&offline(&ops, "")).await;
    let externals = [("lobby", at(lobby.local_addr()))];
    let (_package, games, proxy) = proxy(dir.path(), &ops, &externals, "").await;
    // `Ann` is an operator, who can move, and `Lou` is not.
    let mut lou = join(proxy.local_addr(), "Lou").await;
    let mut ann = join(proxy.local_addr(), "Ann").await;

    // The answer comes after the tree, which the client gets when it joins.
    answered(&mut lou).await;
    assert!(listed(&lou), "{:?}", lou.command_tree());
    // `/version` is still the game instance's.
    let got = told(&mut lou, "version", "Orewyn commit").await;
    assert!(
        got.contains(&message("Minecraft version: 26.4.1")),
        "{got:?}"
    );

    switch(&mut ann, "instance lobby").await;
    answered(&mut ann).await;
    assert!(listed(&ann), "{:?}", ann.command_tree());

    games[0].command("proxy-version");
    let started = clock::now();
    while !logs::lines()
        .iter()
        .any(|line| line.contains("The proxy has /proxy-version"))
    {
        assert!(clock::since(started) < super::messages::WAIT, "not said");
        tokio::task::yield_now().await;
    }

    proxy.shutdown().await;
    for instance in games.into_iter().chain([lobby]) {
        instance.shutdown().await;
    }
}

#[tokio::test]
async fn a_standalone_instance_has_no_proxy_version() {
    let ops = Lists::new("proxy-version-standalone");
    let instance = start(&offline(&ops, "")).await;
    let mut ann = join(instance.local_addr(), "Ann").await;

    let got = told(&mut ann, "proxy-version", "Unknown or incomplete").await;
    assert!(!format!("{got:?}").contains("Orewyn commit"), "{got:?}");
    assert!(!listed(&ann), "{:?}", ann.command_tree());
    instance.shutdown().await;
}
