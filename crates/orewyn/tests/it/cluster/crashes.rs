//! Players of a cluster when an instance is killed, restarted or new to the
//! service ([ADR-0458](../../../../docs/adr/ADR-0458-a-game-instance-holds-its-players.md)).

#![allow(clippy::unwrap_used, reason = "tests")]

use std::path::Path;
use std::time::Duration;

use orewyn::instance::{Instance, Service};

use super::messages::{WAIT, start_game};
use super::play::join;
use super::players::{carries, certificates, proxy_of, served, service_linked};
use super::service::service_config;
use super::switch::switch;
use crate::common;
use common::lists::{Lists, offline, run};

/// A linked game instance on a runtime of its own, whose end is its kill.
pub(super) async fn killable(
    dir: &Path,
    name: &'static str,
    extra: &str,
    address: &str,
) -> (tokio::runtime::Runtime, Instance) {
    let runtime = tokio::runtime::Runtime::new().unwrap();
    let lines = served(dir, name, address);
    let (path, extra) = (dir.to_owned(), extra.to_owned());
    let game = runtime
        .spawn(async move { start_game(&path, name, &extra, &lines, "").await })
        .await
        .unwrap();
    service_linked(&game).await;
    (runtime, game)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_killed_instance_loses_and_doubles_nothing_that_was_saved() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("players-kill");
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
    switch(&mut ann, "instance game-2").await;
    switch(&mut ann, "instance game-1").await;
    // Not saved before the kill.
    run(&mut ann, "give Ann diamond 3").await;
    carries(&mut ann, 8).await;
    killed.shutdown_background();
    drop(ann);
    let mut linked = proxy.linked();
    let one = tokio::time::timeout(WAIT, linked.wait_for(|l| l.len() == 1)).await;
    one.unwrap().unwrap();

    let mut ann = join(proxy.local_addr(), "Ann").await;
    // Not before the service takes the lost instance's players over.
    let long = Duration::from_secs(60);
    assert!(ann.wait_for_chunks(9, long).await.unwrap(), "no chunks");
    carries(&mut ann, 5).await;
    proxy.shutdown().await;
    second.shutdown().await;
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restarted_instance_gives_back_what_it_held_when_it_was_killed() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("players-restart");
    certificates(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let address = service.local_addr().to_string();
    let extra = offline(&ops, "");
    let (killed, first) = killable(dir.path(), "game-1", &extra, &address).await;
    let proxy = proxy_of(dir.path(), &[("game-1", &first)]).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    killed.shutdown_background();
    proxy.shutdown().await;

    // Linked again, it would keep `Ann` for ever if it forgot that it held them.
    let (again, _first) = killable(dir.path(), "game-1", &extra, &address).await;
    let lines = served(dir.path(), "game-2", &address);
    let second = start_game(dir.path(), "game-2", &extra, &lines, "").await;
    service_linked(&second).await;
    let proxy = proxy_of(dir.path(), &[("game-2", &second)]).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "held for ever");
    proxy.shutdown().await;
    second.shutdown().await;
    again.shutdown_background();
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_player_new_to_the_service_brings_the_local_player_file() {
    let dir = tempfile::tempdir().unwrap();
    let ops = Lists::new("players-adopt");
    let extra = offline(&ops, "");
    let world = format!(
        "storage = \"vanilla:anvil\"\npath = '{}'\n",
        dir.path().join("world").display()
    );
    certificates(dir.path());
    // First on its own cluster, without a service: the file of the world keeps `Ann`.
    let alone = start_game(dir.path(), "game-1", &extra, "", &world).await;
    let proxy = proxy_of(dir.path(), &[("game-1", &alone)]).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    run(&mut ann, "give Ann diamond 9").await;
    proxy.shutdown().await;
    alone.shutdown().await;

    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let lines = served(dir.path(), "game-1", &service.local_addr().to_string());
    let game = start_game(dir.path(), "game-1", &extra, &lines, &world).await;
    service_linked(&game).await;
    let proxy = proxy_of(dir.path(), &[("game-1", &game)]).await;
    let mut ann = join(proxy.local_addr(), "Ann").await;
    assert!(ann.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");
    carries(&mut ann, 9).await;
    proxy.shutdown().await;
    game.shutdown().await;
    service.shutdown().await;
}
