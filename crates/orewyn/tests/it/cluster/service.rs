//! A service instance and the game instances that link to it.

use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, Service};
use orewyn::net::link::{Role, certs};

use crate::common;

const WAIT: Duration = Duration::from_secs(30);

/// A CA in `dir`, with certificates for `service-1` and `game-1`.
pub(super) fn cluster(dir: &Path) {
    certs::create_ca(dir).unwrap();
    for (instance, role) in [("service-1", Role::Service), ("game-1", Role::Game)] {
        certs::issue(dir, &instance.parse().unwrap(), role, 1).unwrap();
    }
}

pub(super) fn service_config(dir: &Path, listen: &str) -> Config {
    Config::from_toml(&format!(
        "mode = \"service\"\n[service]\npath = '{}'\n\
         [cluster]\nname = \"service-1\"\ncertificates = '{}'\nlisten = \"{listen}\"\n",
        dir.join("service.db").display(),
        dir.display(),
    ))
    .unwrap()
}

#[tokio::test(flavor = "multi_thread")]
async fn a_game_instance_links_to_the_service_and_back_after_a_restart() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let service = Service::start(&service_config(dir.path(), "127.0.0.1:0"))
        .await
        .unwrap();
    let address = service.local_addr().to_string();
    let game = start_game(dir.path(), &address).await;
    let mut up = game.service_linked();
    let mut games = service.linked();
    until(up.wait_for(|up| *up)).await;
    until(games.wait_for(|games| games == &["game-1"])).await;

    // The game goes on without it, and links again when it is back.
    service.shutdown().await;
    until(up.wait_for(|up| !*up)).await;
    let service = Service::start(&service_config(dir.path(), &address))
        .await
        .unwrap();
    until(up.wait_for(|up| *up)).await;
    until(service.linked().wait_for(|games| games == &["game-1"])).await;
    game.shutdown().await;
    until(service.linked().wait_for(Vec::is_empty)).await;
    service.shutdown().await;
}

/// A game instance that links to the service at `address`.
pub(super) async fn start_game(dir: &Path, address: &str) -> Instance {
    start_named(dir, "game-1", address).await
}

/// A game instance called `name`, which links to the service at `address`.
pub(super) async fn start_named(dir: &Path, name: &str, address: &str) -> Instance {
    common::start(&format!(
        "mode = \"game\"\n[cluster]\nname = \"{name}\"\ncertificates = '{}'\n\
         listen = \"127.0.0.1:0\"\noutbox = '{}'\n\
         [cluster.service]\nservice-1 = \"{address}\"\n",
        dir.display(),
        dir.join(format!("{name}.db")).display(),
    ))
    .await
}

async fn until<T>(change: impl Future<Output = Result<T, tokio::sync::watch::error::RecvError>>) {
    let _ = tokio::time::timeout(WAIT, change).await.unwrap().unwrap();
}

#[tokio::test]
async fn an_instance_and_a_service_do_not_start_in_each_others_place() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let config = service_config(dir.path(), "127.0.0.1:0");
    let error = Instance::start(&config).await.err().unwrap();
    assert!(
        format!("{error:#}").contains("start a `Service`"),
        "{error:#}"
    );
    let error = Service::start(&Config::from_toml("").unwrap())
        .await
        .err()
        .unwrap();
    assert!(
        format!("{error:#}").contains("not \"service\""),
        "{error:#}"
    );
}

#[tokio::test]
async fn an_unknown_storage_stops_the_start() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let mut config = service_config(dir.path(), "127.0.0.1:0");
    config.service.storage = "none:storage".to_owned();
    let error = Service::start(&config).await.err().unwrap();
    assert!(format!("{error:#}").contains("none:storage"), "{error:#}");
}
