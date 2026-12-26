//! A game instance that stops cleanly has its players moved first
//! ([ADR-0489](../../../../docs/adr/ADR-0489-a-stopping-instance-drains.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use orewyn::instance::Service;
use orewyn::tools::testclient::TestClient;

use super::failover::moved;
use super::messages::{WAIT, start_game, start_game_on};
use super::play::join;
use super::players::{carries, certificates, proxy_of, served, service_linked};
use super::service::service_config;
use crate::common;
use common::lists::{Lists, offline, run};

#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_instance_moves_its_players_with_their_data() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("drain-service");
    certificates(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let address = service.local_addr().to_string();
    let extra = offline(&ops, "");
    let lines = served(dir.path(), "game-1", &address);
    let first = start_game(dir.path(), "game-1", &extra, &lines, "").await;
    service_linked(&first).await;
    let lines = served(dir.path(), "game-2", &address);
    let second = start_game(dir.path(), "game-2", &extra, &lines, "").await;
    service_linked(&second).await;
    let proxy = proxy_of(dir.path(), &[("game-1", &first), ("game-2", &second)]).await;

    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "give Ann diamond 5").await;

    // The client has to answer the move while the instance stops.
    let stop = tokio::spawn(first.shutdown());
    let told = moved(&mut ann).await;
    stop.await.unwrap();
    assert!(told.contains("is restarting. Moving you"), "{told}");
    carries(&mut ann, 5).await;

    // A new player goes to the instance that is left.
    let mut bob: TestClient = join(proxy.local_addr(), "Bob").await;
    assert!(bob.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    let got = format!("{:?}", run(&mut ann, "list").await);
    assert!(got.contains("Bob"), "{got}");
    proxy.shutdown().await;
    second.shutdown().await;
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn with_no_other_instance_the_player_waits_for_the_restart() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("drain-restart");
    certificates(dir.path());
    let extra = offline(&ops, "");
    let only = start_game(dir.path(), "game-1", &extra, "", "").await;
    let address = only.local_addr().to_string();
    let proxy = proxy_of(dir.path(), &[("game-1", &only)]).await;

    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");

    only.shutdown().await;
    let again = start_game_on(&address, dir.path(), "game-1", &extra, "", "").await;
    let told = moved(&mut ann).await;
    assert!(told.contains("is restarting. Moving you"), "{told}");
    proxy.shutdown().await;
    again.shutdown().await;
}
