//! A proxy that stops sends its players to the proxy of `cluster.transfer-to`
//! ([ADR-0492](../../../../docs/adr/ADR-0492-a-stopping-proxy-transfers-its-players.md)).

use crate::common::clock;
use crate::common::scene;
use orewyn::clock::SystemClock;
use std::net::SocketAddr;
use std::time::Duration;

use orewyn::instance::{Instance, Proxy, Service};
use orewyn::net::link::{Role, certs};
use orewyn::tools::testclient::protocol::generated::types::Intent;
use orewyn::tools::testclient::{KeptAlive, LoginOutcome, Seen, TestClient};

use super::messages::{WAIT, linked_games, proxy_in_cluster};
use super::play::join;
use super::players::{carries, certificates, start_linked};
use super::service::service_at;
use crate::common::lists::{Lists, offline, run};

async fn linked(proxy: Proxy) -> Proxy {
    linked_games(&proxy, 1).await;
    proxy
}

/// A service instance, `game-1` which keeps its players there, and two proxies: the first one, which has `cluster` in its
/// `[cluster]` table, and the second, which accepts transfers.
async fn two_proxies(
    dir: &std::path::Path,
    ops: &Lists,
    cluster: impl FnOnce(SocketAddr) -> String,
) -> (Service, Instance, Proxy, Proxy) {
    certificates(dir);
    certs::issue(
        dir,
        &"proxy-2".parse().unwrap(),
        Role::Proxy,
        1,
        &SystemClock,
    )
    .unwrap();
    let service = service_at(dir, "127.0.0.1:0").await;
    let address = service.local_addr().to_string();
    let game = start_linked(dir, "game-1", &offline(ops, &scene::line()), &address, "").await;
    let games = format!("game-1 = \"{}\"\n", game.local_addr());
    let accepting = "allow-transfers = true\n";
    let second = linked(proxy_in_cluster(dir, "proxy-2", &games, accepting, "").await).await;
    let lines = cluster(second.local_addr());
    let first = linked(proxy_in_cluster(dir, "proxy-1", &games, "", &lines).await).await;
    (service, game, first, second)
}

/// Where the client is sent.
pub(super) async fn sent_to(client: &mut TestClient) -> SocketAddr {
    let started = clock::now();
    loop {
        assert!(clock::since(started) < WAIT, "the client is not sent on");
        let seen = client.next_seen(Duration::from_secs(1)).await.unwrap();
        if let Some(Seen::Transfer(host, port)) = seen {
            return SocketAddr::new(host.parse().unwrap(), u16::try_from(port).unwrap());
        }
    }
}

/// Logs `name` in at `address` as a client that was transferred there.
pub(super) async fn arrive(address: SocketAddr, name: &str) -> TestClient {
    let mut client = TestClient::connect(address).await.unwrap();
    client.handshake(Intent::Transfer).await.unwrap();
    let outcome = client.login_after_handshake(name, |_, _| {}).await;
    let outcome = outcome.unwrap();
    assert!(matches!(outcome, LoginOutcome::Finished(_)), "{outcome:?}");
    client.configure(None).await.unwrap();
    client.join().await.unwrap();
    client
}

#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_proxy_sends_its_players_to_another() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("proxy-stop-transfer");
    let to = |second: SocketAddr| format!("transfer-to = \"{second}\"\n");
    let (service, game, first, second) = two_proxies(dir.path(), &ops, to).await;
    let mut ann = join(first.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "scene give Ann 5 diamond").await;

    let stopping = tokio::spawn(first.shutdown());
    let there = sent_to(&mut ann).await;
    assert_eq!(there, second.local_addr());
    drop(ann);
    stopping.await.unwrap();

    let mut ann = arrive(there, "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    carries(&mut ann, 5).await;
    second.shutdown().await;
    game.shutdown().await;
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_without_a_successor_disconnects_its_players() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("proxy-stop-disconnect");
    let (service, game, first, second) = two_proxies(dir.path(), &ops, |_| String::new()).await;
    let mut ann = join(first.local_addr(), "Ann").await;

    let stopping = tokio::spawn(first.shutdown());
    let kept = ann.keep_alive_for(WAIT, true).await.unwrap();
    let reason = "multiplayer.disconnect.server_shutdown".into();
    assert_eq!(kept, KeptAlive::Disconnected(reason));
    drop(ann);
    stopping.await.unwrap();
    second.shutdown().await;
    game.shutdown().await;
    service.shutdown().await;
}
