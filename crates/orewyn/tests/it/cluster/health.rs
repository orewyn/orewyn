//! What a proxy and a service instance answer to health checks.

use orewyn::instance::Service;

use super::players::{certificates, proxy_with, start_linked};
use super::service::service_config;
use crate::common::lists::{Lists, offline};
use crate::metrics::health::until;

const ON: &str = "health = { enabled = true, port = 0 }\n";

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_is_ready_while_a_game_instance_takes_players() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    certificates(dir);
    let ops = Lists::new("cluster-health");
    let mut config = service_config(dir, "127.0.0.1:0");
    config.health = orewyn::config::Config::from_toml(ON).unwrap().health;
    let service = Service::start(&config).await.unwrap();
    let address = service.local_addr().to_string();
    let game = start_linked(dir, "game-1", &offline(&ops, ""), &address, "").await;
    let proxy = proxy_with(dir, &[("game-1", &game)], ON).await;

    for addr in [proxy.health_addr(), service.health_addr()] {
        let addr = addr.unwrap();
        until(addr, "/ready", "200", "ok").await;
        until(addr, "/live", "200", "ok").await;
    }

    game.shutdown().await;
    until(
        proxy.health_addr().unwrap(),
        "/ready",
        "503",
        "no game instance",
    )
    .await;
    until(proxy.health_addr().unwrap(), "/live", "200", "ok").await;

    proxy.shutdown().await;
    service.shutdown().await;
}
