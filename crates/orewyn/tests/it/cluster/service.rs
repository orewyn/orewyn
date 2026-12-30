//! A service instance and the game instances that link to it.

use crate::common::clock;
use crate::common::clock::count_ticks;
use orewyn::clock::SystemClock;
use std::path::Path;
use std::time::Duration;

use orewyn::config::Config;
use orewyn::instance::{Instance, Service, WriteId, open_service_storage, restore_backup};
use orewyn::net::link::{Role, certs};
use orewyn::storage::backup;

use super::modes::game_toml;
use crate::common;
use crate::common::ports::reserved;

const WAIT: Duration = Duration::from_secs(30);

/// A CA in `dir`, with certificates for `service-1` and `game-1`.
pub(crate) fn cluster(dir: &Path) {
    certify(dir, &[("service-1", Role::Service), ("game-1", Role::Game)]);
}

/// A CA in `dir`, with a certificate for each of `instances`.
pub(super) fn certify(dir: &Path, instances: &[(&str, Role)]) {
    certs::create_ca(dir, &SystemClock).unwrap();
    for &(instance, role) in instances {
        certs::issue(dir, &instance.parse().unwrap(), role, 1, &SystemClock).unwrap();
    }
}

/// The service instance of [`service_config`], started.
pub(super) async fn service_at(dir: &Path, listen: &str) -> Service {
    Service::start(&service_config(dir, listen)).await.unwrap()
}

pub(crate) fn service_config(dir: &Path, listen: &str) -> Config {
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
    let address = reserved().to_string();
    let service = service_at(dir.path(), &address).await;
    let game = start_game(dir.path(), &address).await;
    let mut up = game.service_linked();
    let mut games = service.linked();
    until(up.wait_for(|up| *up)).await;
    until(games.wait_for(|games| games == &["game-1"])).await;

    // The game goes on without it, and links again when it is back.
    service.shutdown().await;
    until(up.wait_for(|up| !*up)).await;
    let service = service_at(dir.path(), &address).await;
    until(up.wait_for(|up| *up)).await;
    until(service.linked().wait_for(|games| games == &["game-1"])).await;
    game.shutdown().await;
    until(service.linked().wait_for(Vec::is_empty)).await;
    service.shutdown().await;
}

#[tokio::test(flavor = "multi_thread")]
async fn a_restored_backup_holds_the_storage_of_its_time() {
    let dir = tempfile::tempdir().unwrap();
    cluster(dir.path());
    let mut config = service_config(dir.path(), "127.0.0.1:0");
    let folder = dir.path().join("backups");
    config.backup.folder.clone_from(&folder);
    (config.backup.interval, config.backup.keep) = (20, 1);
    let write = |seq| WriteId {
        writer: "game-1/a",
        seq,
        oldest: 1,
    };
    let storage = open_service_storage(&config.service).await.unwrap();
    assert!(storage.put(write(1), "a", 0, b"one").await.unwrap());

    let service = Service::start(&config).await.unwrap();
    let first = newer_backup(&folder, None).await;
    // The next one replaces it, while the storage is open.
    let second = newer_backup(&folder, Some(&first)).await;
    service.shutdown().await;
    assert_eq!(
        backup::list(&folder).unwrap(),
        std::slice::from_ref(&second)
    );
    assert!(storage.put(write(2), "a", 0, b"two").await.unwrap());
    storage.close().await.unwrap();

    let done = restore_backup(&config, &second).unwrap();
    assert!(done[0].previous.as_ref().unwrap().is_file());
    let storage = open_service_storage(&config.service).await.unwrap();
    assert_eq!(storage.get("a").await.unwrap().unwrap(), b"one");
    storage.close().await.unwrap();
}

/// The newest backup of `folder`, once it is not `last`.
async fn newer_backup(folder: &Path, last: Option<&str>) -> String {
    let newer = async {
        loop {
            let newest = backup::list(folder).unwrap().pop();
            if let Some(name) = newest.filter(|name| Some(name.as_str()) != last) {
                return name;
            }
            clock::sleep(Duration::from_millis(100)).await;
        }
    };
    tokio::time::timeout(WAIT, newer).await.unwrap()
}

/// A game instance that links to the service at `address`.
pub(crate) async fn start_game(dir: &Path, address: &str) -> Instance {
    start_named(dir, "game-1", address).await
}

/// A game instance called `name`, which links to the service at `address`.
pub(super) async fn start_named(dir: &Path, name: &str, address: &str) -> Instance {
    common::start(&format!(
        "{}outbox = '{}'\n[cluster.service]\nservice-1 = \"{address}\"\n",
        game_toml(dir, name),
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
    let error = Instance::start(&config)
        .await
        .inspect(count_ticks)
        .err()
        .unwrap();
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
