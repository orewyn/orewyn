//! A game instance that stops cleanly has its players moved first
//! ([ADR-0489](../../../../docs/adr/ADR-0489-a-stopping-instance-drains.md)).

use crate::common::scene;
use orewyn::tools::testclient::TestClient;

use super::failover::moved;
use super::messages::{WAIT, start_game_on};
use super::play::join;
use super::players::{carries, certificates, proxy_of, start_linked};
use super::service::service_at;
use crate::common::lists::{Lists, offline, run};
use crate::common::ports::reserved;

#[tokio::test(flavor = "multi_thread")]
async fn a_stopping_instance_moves_its_players_with_their_data() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("drain-service");
    certificates(dir.path());
    let service = service_at(dir.path(), "127.0.0.1:0").await;
    let address = service.local_addr().to_string();
    let extra = offline(&ops, &scene::line());
    let first = start_linked(dir.path(), "game-1", &extra, &address, "").await;
    let second = start_linked(dir.path(), "game-2", &extra, &address, "").await;
    let proxy = proxy_of(dir.path(), &[("game-1", &first), ("game-2", &second)]).await;

    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "scene give Ann 5 diamond").await;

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
    let address = reserved().to_string();
    let only = start_game_on(&address, dir.path(), "game-1", &extra, "", "").await;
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
