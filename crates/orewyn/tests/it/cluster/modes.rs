//! A cluster of one proxy and two game instances.

#![allow(clippy::unwrap_used, reason = "tests")]

use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, Proxy};
use orewyn::net::link::{InstanceName, Role, certs};
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};

use crate::common;

const WAIT: Duration = Duration::from_secs(30);

fn name(text: &str) -> InstanceName {
    text.parse().unwrap()
}

/// A CA in `dir`, with certificates for `proxy-1`, `game-1` and `game-2`.
fn cluster(dir: &Path) {
    certs::create_ca(dir).unwrap();
    for (instance, role) in [
        ("proxy-1", Role::Proxy),
        ("game-1", Role::Game),
        ("game-2", Role::Game),
    ] {
        certs::issue(dir, &name(instance), role, 1).unwrap();
    }
}

fn game_toml(dir: &Path, instance: &str) -> String {
    format!(
        "mode = \"game\"\n[cluster]\nname = \"{instance}\"\ncertificates = '{}'\nlisten = \"127.0.0.1:0\"\n",
        dir.display()
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_links_two_game_instances() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let one = common::start(&game_toml(dir.path(), "game-1")).await;
    let two = common::start(&game_toml(dir.path(), "game-2")).await;
    let proxy = Proxy::start(
        &Config::from_toml(&format!(
            "bind = \"127.0.0.1\"\nport = 0\ndata-dir = {:?}\nmode = \"proxy\"\n[cluster]\nname = \"proxy-1\"\ncertificates = '{}'\n\
             [cluster.games]\ngame-1 = \"{}\"\ngame-2 = \"{}\"\n",
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla"),
            dir.path().display(),
            one.local_addr(),
            two.local_addr(),
        ))
        .unwrap(),
    )
    .await
    .unwrap();
    let mut linked = proxy.linked();
    tokio::time::timeout(WAIT, linked.wait_for(|games| games.len() == 2))
        .await
        .unwrap()
        .unwrap();

    // A game instance that stops leaves the set.
    one.shutdown().await;
    let games = tokio::time::timeout(WAIT, linked.wait_for(|games| games.len() == 1))
        .await
        .unwrap()
        .unwrap()
        .clone();
    assert!(games.contains("game-2"));
    proxy.shutdown().await;
    two.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_instance_takes_no_player() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let game = common::start(&game_toml(dir.path(), "game-1")).await;
    let mut socket = tokio::net::TcpStream::connect(game.local_addr())
        .await
        .unwrap();
    // A status handshake and request, as the server list sends them.
    socket
        .write_all(&[7, 0, 0x87, 0x06, 1, b'x', 0, 1, 1, 0])
        .await
        .unwrap();
    let mut answer = Vec::new();
    // The link listener answers with a TLS alert at most, then closes.
    let _ = tokio::time::timeout(WAIT, socket.read_to_end(&mut answer))
        .await
        .unwrap();
    assert!(
        !String::from_utf8_lossy(&answer).contains("version"),
        "{answer:?}"
    );
    game.shutdown().await;
}

#[tokio::test]
async fn a_certificate_of_the_other_role_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let data = concat!(env!("CARGO_MANIFEST_DIR"), "/../../data/vanilla");
    let proxy_as_game = format!("data-dir = {data:?}\n{}", game_toml(dir.path(), "proxy-1"));
    let config = Config::from_toml(&proxy_as_game).unwrap();
    let error = Instance::start(&config).await.err().unwrap();
    assert!(format!("{error:#}").contains("proxy instance"), "{error:#}");
}
