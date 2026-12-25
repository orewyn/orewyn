//! Pushing the metrics, to a collector that keeps what it gets.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use opentelemetry_proto::tonic::collector::metrics::v1::metrics_service_server::{
    MetricsService, MetricsServiceServer,
};
use opentelemetry_proto::tonic::collector::metrics::v1::{
    ExportMetricsServiceRequest, ExportMetricsServiceResponse,
};
use prost::Message as _;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tonic::transport::server::TcpIncoming;
use tonic::{Request, Response, Status};

use crate::common;

/// The names of the metrics that arrived, and the service that sent them.
#[derive(Clone, Default)]
struct Collector(Arc<Mutex<Vec<String>>>);

impl Collector {
    fn keep(&self, request: &ExportMetricsServiceRequest) {
        let mut got = self.0.lock().unwrap();
        for of in &request.resource_metrics {
            let resource = of.resource.iter().flat_map(|r| &r.attributes);
            got.extend(resource.map(|a| format!("{}={:?}", a.key, a.value)));
            let metrics = of.scope_metrics.iter().flat_map(|s| &s.metrics);
            got.extend(metrics.map(|m| m.name.clone()));
        }
    }

    /// The last push is part of the stop, so all is there when it returns.
    fn has_what_an_instance_sends(&self) {
        let got = self.0.lock().unwrap();
        for name in ["minecraft.tick.duration", "player.count", "plugin.count"] {
            assert!(got.iter().any(|g| g == name), "no {name} in {got:?}");
        }
        let service = got.iter().find(|g| g.starts_with("service.name="));
        assert!(service.is_some_and(|s| s.contains("orewyn")), "{got:?}");
    }
}

#[tonic::async_trait]
impl MetricsService for Collector {
    async fn export(
        &self,
        request: Request<ExportMetricsServiceRequest>,
    ) -> Result<Response<ExportMetricsServiceResponse>, Status> {
        self.keep(request.get_ref());
        Ok(Response::new(ExportMetricsServiceResponse::default()))
    }
}

async fn run_an_instance(protocol: &str, collector: SocketAddr) {
    let instance = common::start(&format!(
        "online-mode = false\n[otlp]\nmetrics = true\nprotocol = \"{protocol}\"\nendpoint = \"http://{collector}\"\n"
    ))
    .await;
    assert!(instance.metrics_addr().is_none(), "no endpoint unasked");
    tokio::time::sleep(Duration::from_millis(200)).await;
    instance.shutdown().await;
}

#[tokio::test]
async fn metrics_are_pushed_over_grpc() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let collector = Collector::default();
    let server = tonic::transport::Server::builder()
        .add_service(MetricsServiceServer::new(collector.clone()))
        .serve_with_incoming(TcpIncoming::from(listener));
    tokio::spawn(server);
    run_an_instance("grpc", addr).await;
    collector.has_what_an_instance_sends();
}

#[tokio::test]
async fn metrics_are_pushed_over_http() {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    let collector = Collector::default();
    let keeper = collector.clone();
    tokio::spawn(async move {
        while let Ok((stream, _)) = listener.accept().await {
            tokio::spawn(answer(stream, keeper.clone()));
        }
    });
    run_an_instance("http", addr).await;
    collector.has_what_an_instance_sends();
}

/// Takes one request after another.
async fn answer(stream: TcpStream, collector: Collector) {
    let mut stream = BufReader::new(stream);
    loop {
        let (mut first, mut length) = (String::new(), 0);
        if stream.read_line(&mut first).await.unwrap_or(0) == 0 {
            return;
        }
        assert!(first.starts_with("POST /v1/metrics "), "{first}");
        loop {
            let mut header = String::new();
            stream.read_line(&mut header).await.unwrap();
            let header = header.trim().to_ascii_lowercase();
            if let Some(n) = header.strip_prefix("content-length:") {
                length = n.trim().parse().unwrap();
            }
            if header.is_empty() {
                break;
            }
        }
        let mut body = vec![0; length];
        stream.read_exact(&mut body).await.unwrap();
        collector.keep(&ExportMetricsServiceRequest::decode(body.as_slice()).unwrap());
        let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
        stream.write_all(ok).await.unwrap();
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
