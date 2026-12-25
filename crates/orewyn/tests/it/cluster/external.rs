//! A proxy sends players to external instances, which speak the Java protocol
//! ([ADR i0271](../../../../docs/adr/i0271-external-instances.md)). A
//! standalone orewyn instance stands in for a Paper or vanilla server here.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use orewyn::config::Config;
use orewyn::instance::{Instance, Proxy, WorldProviders};
use orewyn::tools::testclient::{LoginOutcome, Pumped, TestClient};

use super::messages::{WAIT, games_of, start_proxy};
use super::play::join;
use crate::common;
use common::lists::{Lists, offline, run};
use common::packages::package_of;
use common::plugins::Dir;
use common::worlds::seen;

async fn external(extra: &str) -> Instance {
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let config = Config::from_toml(&format!(
        "data-dir = {data:?}\nbind = \"127.0.0.1\"\nport = 0\n{extra}\
         [worlds]\nview-distance = 2\n[worlds.\"orewyn:world\"]\n\
         generator = \"test:flat\"\nspawn = [0.5, 63.0, 0.5]\n"
    ))
    .unwrap();
    let providers = WorldProviders::default().generator("test:flat", common::flat::flat());
    Instance::start_full(&config, Vec::new(), None, &providers)
        .await
        .unwrap()
}

/// A game instance behind a proxy that also knows `externals`, as name and
/// address. `test:route` sends players to them by their name.
async fn proxy(
    dir: &std::path::Path,
    ops: &Lists,
    externals: &[(&str, String)],
) -> (Dir, Vec<Instance>, Proxy) {
    // The proxy unloads a plugin whose file is gone, so the folder stays.
    let package = package_of("orewyn_test_route");
    let plugins = format!(
        "plugins = {{ dir = {:?}, cache-dir = \"\" }}\n",
        package.path.display().to_string()
    );
    let game = offline(ops, "");
    let (games, addresses) = games_of(dir, &[&game]).await;
    // The tables of the external instances come after `[cluster.games]`.
    let mut lines = addresses;
    for (name, address) in externals {
        write!(
            lines,
            "[cluster.external.{name}]\naddress = \"{address}\"\n"
        )
        .unwrap();
    }
    let proxy = start_proxy(dir, "proxy-1", &lines, &plugins).await;
    let mut linked = proxy.linked();
    tokio::time::timeout(WAIT, linked.wait_for(|linked| !linked.is_empty()))
        .await
        .unwrap()
        .unwrap();
    (package, games, proxy)
}

/// The reason that a login through the proxy is refused with.
async fn refused(proxy: SocketAddr, name: &str) -> String {
    let mut client = TestClient::connect(proxy).await.unwrap();
    match client.login(name, |_, _| {}).await.unwrap() {
        LoginOutcome::Disconnected(reason) => reason.to_string(),
        LoginOutcome::Finished(_) => panic!("{name} was let in"),
    }
}

async fn closed(client: &mut TestClient) -> Pumped {
    client
        .pump_play(Instant::now() + Duration::from_secs(10))
        .await
        .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_of_a_proxy_plays_on_an_external_instance() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("external");
    let lobby = external(&offline(&ops, "max-players = 1\n")).await;
    let online = external(&ops.toml()).await;
    let closed_port = std::net::TcpListener::bind("127.0.0.1:0")
        .unwrap()
        .local_addr()
        .unwrap();
    let externals = [
        ("lobby", lobby.local_addr().to_string()),
        ("online", online.local_addr().to_string()),
        ("gone", closed_port.to_string()),
    ];
    let (_package, _games, proxy) = proxy(dir.path(), &ops, &externals).await;
    let front = proxy.local_addr();

    let mut ann = join(front, "Ann").await;
    let mut lou = join(front, "Lou").await;
    seen(&mut ann, 400).await;
    seen(&mut lou, 400).await;
    // Each is on their own instance, and packets cross both ways.
    let on_lobby = format!("{:?}", run(&mut lou, "list").await);
    assert!(
        on_lobby.contains("Lou") && !on_lobby.contains("Ann"),
        "{on_lobby}"
    );
    lou.say("hello lobby").await.unwrap();
    let heard = format!("{:?}", seen(&mut lou, 800).await);
    assert!(heard.contains("hello lobby"), "{heard}");
    let elsewhere = format!("{:?}", seen(&mut ann, 400).await);
    assert!(!elsewhere.contains("hello lobby"), "{elsewhere}");

    // What the external instance says to a login reaches the player.
    let full = refused(front, "Lea").await;
    assert!(full.contains("The server is full"), "{full}");
    let got = refused(front, "Locked").await;
    assert!(got.contains("Cannot join the instance online."), "{got}");
    let got = refused(front, "Gone").await;
    assert!(got.contains("Cannot join the instance gone."), "{got}");

    // So does what it says when it ends the connection.
    lobby.shutdown().await;
    let end = closed(&mut lou).await;
    assert!(end.closed && end.reason.is_some(), "{end:?}");
}
