//! A proxy sends players to external instances, which speak the Java protocol
//! ([ADR i0271](../../../../docs/adr/i0271-external-instances.md)). A
//! standalone orewyn instance stands in for a Paper or vanilla server here.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::time::{Duration, Instant};

use orewyn::config::Config;
use orewyn::instance::{Instance, Proxy, WorldProviders};
use orewyn::tools::testclient::{LoginOutcome, Pumped, Seen, TestClient};

use super::messages::{WAIT, games_of, start_proxy};
use super::play::join;
use super::switch::{ask, switch};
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
    // The proxy's own operators may move players off an external instance.
    let extra = format!("{}{plugins}", ops.toml());
    let proxy = start_proxy(dir, "proxy-1", &lines, &extra).await;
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
        ("lobby", lobby.local_addr().to_string()),
        ("online", online.local_addr().to_string()),
    ];
    let (_package, games, proxy) = proxy(dir.path(), &ops, &externals).await;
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
