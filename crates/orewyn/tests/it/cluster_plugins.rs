//! Plugins load by their role: a proxy runs the plugins of the role `proxy`,
//! which route and check each new player
//! ([ADR i0269](../../../../docs/adr/i0269-plugins-on-a-proxy.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::net::SocketAddr;

use orewyn::model::{LoginDecision, LoginRequest};
use orewyn::tools::testclient::{LoginOutcome, TestClient};

use crate::cluster_messages::{cluster_with, connection, profile};
use crate::cluster_play::join;
use crate::common;
use common::lists::{Lists, offline, run};
use common::packages::package_of;
use common::worlds::seen;

/// The reason that the proxy gives a login that it refuses.
async fn refused(proxy: SocketAddr, name: &str) -> String {
    let mut client = TestClient::connect(proxy).await.unwrap();
    match client.login(name, |_, _| {}).await.unwrap() {
        LoginOutcome::Disconnected(reason) => reason.to_string(),
        LoginOutcome::Finished(_) => panic!("{name} was let in"),
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_plugin_routes_and_checks_players_by_name() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("route");
    let package = package_of("orewyn_test_route");
    let plugins = format!(
        "plugins = {{ dir = {:?}, cache-dir = \"\" }}\n",
        package.path.display().to_string()
    );
    let game = offline(&ops, &format!("max-players = 100\n{plugins}"));
    // The crowd below comes from one address.
    let front = format!("max-connections-per-address = 64\n{plugins}");
    let (games, proxy) = cluster_with(dir.path(), &[&game, &game], &front).await;

    // Each side loads the plugins of its role only.
    assert_eq!(proxy.load_report().loaded, ["test:route"]);
    assert_eq!(
        proxy.load_report().disabled,
        [(
            "test:route-game".to_owned(),
            "it runs only in game instances".to_owned()
        )]
    );
    assert_eq!(games[0].load_report().loaded, ["test:route-game"]);
    assert_eq!(
        games[0].load_report().disabled,
        [(
            "test:route".to_owned(),
            "it runs only in proxy instances".to_owned()
        )]
    );

    let mut ann = join(proxy.local_addr(), "Ann").await;
    let mut bo = join(proxy.local_addr(), "Bo").await;
    seen(&mut ann, 400).await;
    seen(&mut bo, 400).await;
    let on_first = format!("{:?}", run(&mut ann, "list").await);
    let on_second = format!("{:?}", run(&mut bo, "list").await);
    assert!(
        on_first.contains("Ann") && !on_first.contains("Bo"),
        "{on_first}"
    );
    assert!(
        on_second.contains("Bo") && !on_second.contains("Ann"),
        "{on_second}"
    );

    let got = refused(proxy.local_addr(), "Barred").await;
    assert!(got.contains("barred by the proxy"), "{got}");
    let got = refused(proxy.local_addr(), "Lost").await;
    assert!(got.contains("There is no instance named game-9"), "{got}");
    // The game instance's plugins still check the players of the proxy.
    let got = refused(proxy.local_addr(), "Ungamed").await;
    assert!(got.contains("barred by the game plugin"), "{got}");

    // The proxy's kernel caps nobody: the limit is the game instance's.
    let mut crowd = Vec::new();
    for n in 0..20 {
        crowd.push(join(proxy.local_addr(), &format!("Guest{n}")).await);
    }

    // Only a proxy plugin picks an instance: a game instance answers `Allow`.
    let request = LoginRequest {
        profile: profile("Strayed"),
        connection: connection(),
        cookies: Vec::new(),
    };
    let game_1 = proxy.game("game-1").unwrap();
    assert_eq!(game_1.login(request).await, LoginDecision::Allow);

    proxy.shutdown().await;
    for game in games {
        game.shutdown().await;
    }
}
