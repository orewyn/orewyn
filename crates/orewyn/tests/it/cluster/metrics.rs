//! Every kind of instance has metrics.

use orewyn::instance::Service;

use super::messages::WAIT;
use super::play::join;
use super::players::{certificates, proxy_with, start_linked};
use super::service::service_config;
use crate::common::lists::{Lists, offline};
use crate::metrics::{every_series_is_in_the_registry, get, sample};

const ON: &str = "metrics = { enabled = true, port = 0 }\n";

#[tokio::test(flavor = "multi_thread")]
async fn a_proxy_a_game_and_a_service_count_their_links_and_players() {
    let dir = tempfile::tempdir().unwrap();
    let dir = dir.path();
    certificates(dir);
    let ops = Lists::new("cluster-metrics");
    let mut config = service_config(dir, "127.0.0.1:0");
    config.metrics = Some(([127, 0, 0, 1], 0).into());
    let service = Service::start(&config).await.unwrap();
    let address = service.local_addr().to_string();
    let game = start_linked(dir, "game-1", &offline(&ops, ON), &address, "").await;
    let proxy = proxy_with(dir, &[("game-1", &game)], ON).await;
    let mut client = join(proxy.local_addr(), "Ann").await;
    // The game counts her after the tick that sends her chunks.
    assert!(client.wait_for_chunks(9, WAIT).await.unwrap(), "no chunks");

    let of_proxy = get(proxy.metrics_addr().unwrap(), "/metrics").await;
    let of_game = get(game.metrics_addr().unwrap(), "/metrics").await;
    let of_service = get(service.metrics_addr().unwrap(), "/metrics").await;
    for (text, name) in [
        (&of_proxy, "proxy-1"),
        (&of_game, "game-1"),
        (&of_service, "service-1"),
    ] {
        every_series_is_in_the_registry(text);
        assert!((sample(text, "cluster_link_count ") - 1.0).abs() < 0.1);
        let instance = format!("service_instance_id=\"{name}\"");
        assert!(text.contains(&instance), "no {instance} in {text}");
    }
    assert!(sample(&of_proxy, "player_count ") >= 1.0);
    assert!(sample(&of_proxy, "player_login_duration_seconds_count ") >= 1.0);
    assert!(sample(&of_game, "player_count ") >= 1.0);

    drop(client);
    proxy.shutdown().await;
    game.shutdown().await;
    service.shutdown().await;
}
