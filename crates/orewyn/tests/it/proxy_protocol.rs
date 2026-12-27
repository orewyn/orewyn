//! The PROXY protocol: behind a load balancer a player has the address that
//! the header names, for limits and bans
//! ([ADR-0337](../../../../docs/adr/ADR-0337-proxy-protocol-from-trusted-addresses.md)).

#![allow(clippy::unwrap_used, clippy::panic, reason = "tests fail loudly")]

use crate::common;

use common::lists::Lists;
use common::plugins::{self, stage};
use orewyn::instance::Instance;
use orewyn::kernel::replay::read;
use orewyn::model::Input;
use orewyn::tools::testclient::{LoginOutcome, TestClient};

/// An instance that trusts `balancer` and lets one address hold one connection.
async fn start(lists: &Lists, balancer: &str) -> Instance {
    common::start(&format!(
        "online-mode = false\nmax-connections-per-address = 1\n\
         proxy-protocol-trusted = [{balancer:?}]\n{}",
        lists.toml()
    ))
    .await
}

/// A version 1 header for a client at `source`.
fn v1(source: &str) -> Vec<u8> {
    format!("PROXY TCP4 {source} 127.0.0.1 50000 25565\r\n").into_bytes()
}

/// A version 2 header for a client at `source`.
fn v2(source: [u8; 4]) -> Vec<u8> {
    let fixed: &[u8] = b"\r\n\r\n\0\r\nQUIT\n\x21\x11\0\x0c";
    let rest: &[u8] = &[127, 0, 0, 1, 0xc3, 0x50, 0x63, 0xdd];
    [fixed, &source, rest].concat()
}

/// Logs in as `name` behind `header`.
async fn join(instance: &Instance, header: &[u8], name: &str) -> (TestClient, LoginOutcome) {
    let mut client = TestClient::connect_through(instance.local_addr(), header)
        .await
        .unwrap();
    let outcome = client.login(name, |_, _| {}).await.unwrap();
    (client, outcome)
}

fn reason(outcome: &LoginOutcome) -> String {
    match outcome {
        LoginOutcome::Disconnected(reason) => reason.to_string(),
        LoginOutcome::Finished(_) => panic!("joined"),
    }
}

#[tokio::test]
async fn limits_and_bans_apply_to_the_address_in_the_header() {
    let lists = Lists::new("proxy-bans");
    let instance = start(&lists, "127.0.0.0/8").await;
    instance.command("ban-ip 203.0.113.9");
    let (_alex, outcome) = join(&instance, &v1("203.0.113.7"), "Alex").await;
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");

    // The share of one address is taken, whichever version names it.
    let (_again, outcome) = join(&instance, &v2([203, 0, 113, 7]), "Sam").await;
    assert!(reason(&outcome).contains("Too many connections"));
    // Another player behind the same balancer has a share of their own.
    let (_kim, outcome) = join(&instance, &v2([203, 0, 113, 8]), "Kim").await;
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");

    let (_banned, outcome) = join(&instance, &v2([203, 0, 113, 9]), "Eve").await;
    assert!(reason(&outcome).contains("banned"), "{outcome:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn the_addresses_of_one_ipv6_network_share_one_place() {
    let v6 = |source: &str| format!("PROXY TCP6 {source} ::1 50000 25565\r\n").into_bytes();
    let lists = Lists::new("proxy-ipv6");
    let instance = start(&lists, "127.0.0.1").await;
    let (_alex, outcome) = join(&instance, &v6("2001:db8:0:1::1"), "Alex").await;
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");

    let (_again, outcome) = join(&instance, &v6("2001:db8:0:1::2"), "Sam").await;
    assert!(reason(&outcome).contains("Too many connections"));
    let (_kim, outcome) = join(&instance, &v6("2001:db8:0:2::1"), "Kim").await;
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    instance.shutdown().await;
}

#[tokio::test]
async fn a_connection_without_a_header_or_from_elsewhere_is_closed() {
    let header = v1("203.0.113.7");
    let lists = Lists::new("proxy-refused");
    // A client sends its handshake where the header belongs.
    let instance = start(&lists, "127.0.0.1").await;
    let mut plain = TestClient::connect(instance.local_addr()).await.unwrap();
    assert!(plain.login("Alex", |_, _| {}).await.is_err());
    instance.shutdown().await;

    let instance = start(&lists, "192.0.2.1").await;
    let mut other = TestClient::connect_through(instance.local_addr(), &header)
        .await
        .unwrap();
    assert!(other.is_closed().await);
    instance.shutdown().await;
}

#[tokio::test]
async fn the_game_hears_of_the_address_in_the_header() {
    let lists = Lists::new("proxy-login");
    let dir = tempfile::tempdir().unwrap();
    let replay = dir.path().join("login.orewynrpl");
    // The plugin helper, because it records where the config says.
    let extra = format!(
        "proxy-protocol-trusted = [\"127.0.0.1\"]\n{}\
         [replay]\nrecord = true\npath = {replay:?}\n",
        lists.toml()
    );
    let instance = plugins::start(&stage(&[]), &extra).await;
    let (mut alex, outcome) = join(&instance, &v1("203.0.113.7"), "Alex").await;
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    alex.configure(None).await.unwrap();
    alex.join().await.unwrap();
    instance.shutdown().await;

    let recorded = read(&std::fs::read(&replay).unwrap()).unwrap();
    let joined: Vec<_> = recorded
        .ticks
        .iter()
        .flat_map(|t| t.inputs.iter().flat_map(Input::flat))
        .filter_map(|i| match i {
            Input::Joined { connection, .. } => Some(connection.remote_ip.to_string()),
            _ => None,
        })
        .collect();
    assert_eq!(joined, ["203.0.113.7"]);
}
