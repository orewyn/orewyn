//! Pushing the metrics to a collector.

use crate::common::clock;
use std::net::SocketAddr;
use std::time::Duration;

use tokio::net::TcpListener;

use super::collector::Collector;
use crate::common;

async fn run_an_instance(protocol: &str, collector: SocketAddr) {
    let instance = common::start(&format!(
        "online-mode = false\n[otlp]\nmetrics = true\nprotocol = \"{protocol}\"\nendpoint = \"http://{collector}\"\n"
    ))
    .await;
    assert!(instance.metrics_addr().is_none(), "no endpoint unasked");
    clock::sleep(Duration::from_millis(200)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn metrics_are_pushed_over_http_and_grpc() {
    for protocol in ["http", "grpc"] {
        let (collector, addr) = Collector::start(protocol).await;
        run_an_instance(protocol, addr).await;
        // The last push is part of the stop, so all is there.
        let got = collector.0.lock().unwrap();
        for name in ["minecraft.tick.duration", "player.count", "plugin.count"] {
            let there = got.metrics.iter().any(|m| m == name);
            assert!(there, "{protocol}: no {name} in {:?}", got.metrics);
        }
        let service = got
            .resources
            .iter()
            .find(|r| r.starts_with("service.name="));
        assert!(service.is_some_and(|s| s.contains("orewyn")), "{protocol}");
    }
}

/// A collector that is away costs nothing but a line in the log.
#[tokio::test]
async fn an_instance_runs_and_stops_without_its_collector() {
    let gone = {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        listener.local_addr().unwrap()
    };
    for protocol in ["http", "grpc"] {
        let run = run_an_instance(protocol, gone);
        tokio::time::timeout(Duration::from_secs(30), run)
            .await
            .expect("the stop does not wait for the collector");
    }
}
