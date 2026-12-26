//! An OpenTelemetry collector that keeps what it gets.

use std::collections::BTreeMap;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use opentelemetry_proto::tonic::collector::logs::v1::ExportLogsServiceRequest;
use opentelemetry_proto::tonic::collector::metrics::v1::metrics_service_server::{
    MetricsService, MetricsServiceServer,
};
use opentelemetry_proto::tonic::collector::metrics::v1::{
    ExportMetricsServiceRequest, ExportMetricsServiceResponse,
};
use opentelemetry_proto::tonic::collector::trace::v1::trace_service_server::{
    TraceService, TraceServiceServer,
};
use opentelemetry_proto::tonic::collector::trace::v1::{
    ExportTraceServiceRequest, ExportTraceServiceResponse,
};
use opentelemetry_proto::tonic::common::v1::any_value::Value;
use opentelemetry_proto::tonic::logs::v1::LogRecord;
use opentelemetry_proto::tonic::trace::v1::Span;
use prost::Message;
use tokio::io::{AsyncBufReadExt as _, AsyncReadExt as _, AsyncWriteExt as _, BufReader};
use tokio::net::{TcpListener, TcpStream};
use tonic::transport::server::TcpIncoming;
use tonic::{Request, Response, Status};

/// What arrived.
#[derive(Default)]
pub(super) struct Got {
    /// The attributes of the senders, as `name=value`.
    pub(super) resources: Vec<String>,
    /// The names of the metrics.
    pub(super) metrics: Vec<String>,
    pub(super) spans: Vec<Span>,
    /// The `service.instance.id` of each span's sender, by span ID.
    pub(super) senders: BTreeMap<Vec<u8>, String>,
    pub(super) logs: Vec<LogRecord>,
}

#[derive(Clone, Default)]
pub(super) struct Collector(pub(super) Arc<Mutex<Got>>);

impl Collector {
    /// A collector that listens, over `http` or `grpc`.
    pub(super) async fn start(protocol: &str) -> (Self, SocketAddr) {
        let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
        let addr = listener.local_addr().unwrap();
        let collector = Self::default();
        if protocol == "grpc" {
            let server = tonic::transport::Server::builder()
                .add_service(MetricsServiceServer::new(collector.clone()))
                .add_service(TraceServiceServer::new(collector.clone()))
                .serve_with_incoming(TcpIncoming::from(listener));
            tokio::spawn(server);
        } else {
            let keeper = collector.clone();
            tokio::spawn(async move {
                while let Ok((stream, _)) = listener.accept().await {
                    tokio::spawn(answer(stream, keeper.clone()));
                }
            });
        }
        (collector, addr)
    }

    fn keep_metrics(&self, request: ExportMetricsServiceRequest) {
        let mut got = self.0.lock().unwrap();
        for of in request.resource_metrics {
            let resource = of.resource.into_iter().flat_map(|r| r.attributes);
            got.resources
                .extend(resource.map(|a| format!("{}={:?}", a.key, a.value)));
            let metrics = of.scope_metrics.into_iter().flat_map(|s| s.metrics);
            got.metrics.extend(metrics.map(|m| m.name));
        }
    }

    fn keep_spans(&self, request: ExportTraceServiceRequest) {
        let mut got = self.0.lock().unwrap();
        for of in request.resource_spans {
            let resource = of.resource.into_iter().flat_map(|r| r.attributes);
            let sender = resource
                .filter(|a| a.key == "service.instance.id")
                .find_map(|a| match a.value?.value? {
                    Value::StringValue(id) => Some(id),
                    _ => None,
                })
                .unwrap_or_default();
            for span in of.scope_spans.into_iter().flat_map(|s| s.spans) {
                got.senders.insert(span.span_id.clone(), sender.clone());
                got.spans.push(span);
            }
        }
    }

    fn keep_logs(&self, request: ExportLogsServiceRequest) {
        let scopes = request.resource_logs.into_iter().flat_map(|r| r.scope_logs);
        let logs = scopes.flat_map(|s| s.log_records);
        self.0.lock().unwrap().logs.extend(logs);
    }
}

#[tonic::async_trait]
impl MetricsService for Collector {
    async fn export(
        &self,
        request: Request<ExportMetricsServiceRequest>,
    ) -> Result<Response<ExportMetricsServiceResponse>, Status> {
        self.keep_metrics(request.into_inner());
        Ok(Response::new(ExportMetricsServiceResponse::default()))
    }
}

#[tonic::async_trait]
impl TraceService for Collector {
    async fn export(
        &self,
        request: Request<ExportTraceServiceRequest>,
    ) -> Result<Response<ExportTraceServiceResponse>, Status> {
        self.keep_spans(request.into_inner());
        Ok(Response::new(ExportTraceServiceResponse::default()))
    }
}

/// Takes one request over HTTP after another.
async fn answer(stream: TcpStream, collector: Collector) {
    let mut stream = BufReader::new(stream);
    loop {
        let (mut first, mut length) = (String::new(), 0);
        if stream.read_line(&mut first).await.unwrap_or(0) == 0 {
            return;
        }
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
        let body = body.as_slice();
        match first.split(' ').nth(1) {
            Some("/v1/metrics") => collector.keep_metrics(Message::decode(body).unwrap()),
            Some("/v1/traces") => collector.keep_spans(Message::decode(body).unwrap()),
            Some("/v1/logs") => collector.keep_logs(Message::decode(body).unwrap()),
            _ => panic!("{first}"),
        }
        let ok = b"HTTP/1.1 200 OK\r\nContent-Length: 0\r\n\r\n";
        stream.write_all(ok).await.unwrap();
    }
}
