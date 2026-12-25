//! Every kind of instance has metrics.

use std::fmt::Write as _;

use orewyn::instance::Service;

use super::messages::{WAIT, start_game, start_proxy};
use super::play::join;
use super::players::{certificates, served, service_linked};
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
    let served = served(dir, "game-1", &service.local_addr().to_string());
    let game = start_game(dir, "game-1", &offline(&ops, ON), &served, "").await;
    service_linked(&game).await;
    let mut games = String::new();
    writeln!(games, "game-1 = \"{}\"", game.local_addr()).unwrap();
    let proxy = start_proxy(dir, "proxy-1", &games, ON).await;
    let mut linked = proxy.linked();
    let up = tokio::time::timeout(WAIT, linked.wait_for(|l| l.len() == 1)).await;
    up.unwrap().unwrap();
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
