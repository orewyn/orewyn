//! The players of a game instance that is lost move to another one on the
//! same connection ([ADR-0301](../../../../docs/adr/ADR-0301-players-of-a-lost-instance-move.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::fmt::Write as _;
use std::time::{Duration, Instant};

use orewyn::instance::{Instance, Service};
use orewyn::net::link::Role;
use orewyn::net::link::certs;
use orewyn::tools::testclient::{Seen, TestClient};

use super::crashes::killable;
use super::messages::{WAIT, proxy_in_cluster, start_game};
use super::play::join;
use super::players::{carries, certificates, proxy_of, served, service_linked};
use super::service::service_config;
use crate::common;
use common::lists::{Lists, offline, run};

/// The time within which a player of a lost instance is on another one.
const STATED: Duration = Duration::from_secs(60);

/// Follows a client that was moved, and returns what it was told before.
pub(super) async fn moved(client: &mut TestClient) -> String {
    let started = Instant::now();
    let mut told = String::new();
    loop {
        assert!(started.elapsed() < STATED, "not moved: {told}");
        match client.next_seen(Duration::from_secs(1)).await.unwrap() {
            Some(Seen::Reconfigure) => break,
            Some(Seen::Message(text)) => told.push_str(&text),
            _ => {}
        }
    }
    client.reconfigure().await.unwrap();
    assert!(client.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    told
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_of_a_killed_instance_moves_to_another_with_what_was_saved() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("failover-service");
    certificates(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let address = service.local_addr().to_string();
    let extra = offline(&ops, "");
    let (killed, first) = killable(dir.path(), "game-1", &extra, &address).await;
    let lines = served(dir.path(), "game-2", &address);
    let second = start_game(dir.path(), "game-2", &extra, &lines, "").await;
    service_linked(&second).await;
    let proxy = proxy_of(dir.path(), &[("game-1", &first), ("game-2", &second)]).await;

    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "give Ann diamond 5").await;
    // A switch saves the player.
    super::switch::switch(&mut ann, "instance game-2").await;
    super::switch::switch(&mut ann, "instance game-1").await;
    killed.shutdown_background();

    let told = moved(&mut ann).await;
    assert!(told.contains("is gone. Moving you"), "{told}");
    carries(&mut ann, 5).await;
    proxy.shutdown().await;
    second.shutdown().await;
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn the_fallback_order_skips_an_instance_that_refuses_the_player() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path();
    certs::create_ca(path).unwrap();
    for (name, role) in [
        ("proxy-1", Role::Proxy),
        ("game-1", Role::Game),
        ("game-2", Role::Game),
        ("game-3", Role::Game),
        ("game-4", Role::Game),
    ] {
        certs::issue(path, &name.parse().unwrap(), role, 1).unwrap();
    }
    let ops = Lists::new("failover-order");
    let extra = offline(&ops, "");
    let nobody = Lists::new("failover-nobody");
    nobody.write("ops.json", "[]");
    let closed = offline(&nobody, "white-list = true\n");
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let (owned, lines) = (path.to_owned(), extra.clone());
    let first = runtime
        .spawn(async move { start_game(&owned, "game-1", &lines, "", "").await })
        .await
        .unwrap();
    // `game-2` comes first by name and is not in the order.
    let others: [(&str, Instance); 3] = [
        ("game-2", start_game(path, "game-2", &extra, "", "").await),
        ("game-3", start_game(path, "game-3", &closed, "", "").await),
        ("game-4", start_game(path, "game-4", &extra, "", "").await),
    ];
    let mut addresses = format!("game-1 = \"{}\"\n", first.local_addr());
    for (name, game) in &others {
        writeln!(addresses, "{name} = \"{}\"", game.local_addr()).unwrap();
    }
    let order = "fallback = [\"game-3\", \"game-4\"]\n";
    let proxy = proxy_in_cluster(path, "proxy-1", &addresses, "", order).await;
    let mut linked = proxy.linked();
    let all = tokio::time::timeout(WAIT, linked.wait_for(|l| l.len() == 4)).await;
    all.unwrap().unwrap();

    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    runtime.shutdown_background();

    moved(&mut ann).await;
    let got = format!("{:?}", run(&mut ann, "instance game-4").await);
    assert!(got.contains("You are already on game-4."), "{got}");
    proxy.shutdown().await;
    for (_, game) in others {
        game.shutdown().await;
    }
}
