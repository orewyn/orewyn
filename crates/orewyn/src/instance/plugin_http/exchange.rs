//! One request and its response.

use std::net::IpAddr;
use std::time::{Duration, Instant};

use crate::model::EdgeLink;
use http_body_util::{BodyExt as _, Full, Limited};
use hyper::body::{Bytes, Incoming};
use hyper::header::{HOST, HeaderName, HeaderValue};
use hyper::{Request, Response, StatusCode};
use opentelemetry::propagation::TextMapPropagator as _;
use opentelemetry_http::HeaderExtractor;
use opentelemetry_sdk::propagation::TraceContextPropagator;
use orewyn_shared::world::http;
use tracing::Instrument as _;
use tracing::field::Empty;
use tracing_opentelemetry::OpenTelemetrySpanExt as _;

use crate::telemetry::spans;

/// Time to send the body.
const BODY_TIMEOUT: Duration = Duration::from_secs(10);
/// Time for a plugin to respond.
const ANSWER_TIMEOUT: Duration = Duration::from_secs(30);

pub(super) struct Exchange {
    pub(super) link: EdgeLink,
    /// The listener is on localhost, so only localhost is a valid `Host`.
    pub(super) local_only: bool,
}

impl Exchange {
    pub(super) async fn answer(&self, request: Request<Incoming>) -> Response<Full<Bytes>> {
        let (started, method) = (Instant::now(), request.method().clone());
        let span = tracing::info_span!(
            parent: None,
            "http.server.request",
            otel.name = %method,
            otel.kind = "server",
            http.request.method = %method,
            url.scheme = "http",
            url.path = request.uri().path(),
            http.response.status_code = Empty,
            error.type = Empty,
            otel.status_code = Empty,
        );
        // The trace of the caller goes on here.
        let caller = TraceContextPropagator::new().extract(&HeaderExtractor(request.headers()));
        let _ = span.set_parent(caller);
        let response = match self.ask(request).instrument(span.clone()).await {
            Ok(response) => written(response),
            Err(status) => written(http::Response::new(status.as_u16())),
        };
        let status = response.status();
        span.record("http.response.status_code", status.as_u16());
        spans::failed(&span, status.is_server_error().then_some("server_error"));
        self.link
            .instruments
            .http_server(started.elapsed(), method.as_str(), status.as_u16());
        response
    }

    async fn ask(&self, request: Request<Incoming>) -> Result<http::Response, StatusCode> {
        // A web page that points its own name at 127.0.0.1 keeps that name in
        // `Host`: refusing it stops DNS rebinding.
        let host = request.headers().get(HOST);
        if self.local_only && !host.is_none_or(|h| h.to_str().is_ok_and(is_local)) {
            return Err(StatusCode::FORBIDDEN);
        }
        let (head, body) = request.into_parts();
        let body = Limited::new(body, http::MAX_REQUEST_BODY).collect();
        let body = tokio::time::timeout(BODY_TIMEOUT, body)
            .await
            .map_err(|_| StatusCode::REQUEST_TIMEOUT)?
            .map_err(|_| StatusCode::PAYLOAD_TOO_LARGE)?
            .to_bytes();
        let headers = head
            .headers
            .iter()
            .filter_map(|(n, v)| Some((n.as_str().to_owned(), v.to_str().ok()?.to_owned())))
            .collect();
        let request = http::Request {
            method: head.method.as_str().to_owned(),
            path: head.uri.path().to_owned(),
            query: head.uri.query().unwrap_or_default().to_owned(),
            headers,
            body: body.to_vec(),
        };
        let response = self
            .link
            .http(request)
            .ok_or(StatusCode::SERVICE_UNAVAILABLE)?;
        tokio::time::timeout(ANSWER_TIMEOUT, response)
            .await
            .map_err(|_| StatusCode::GATEWAY_TIMEOUT)?
            .map_err(|_| StatusCode::SERVICE_UNAVAILABLE)
    }
}

/// Whether a `Host` header names this machine.
fn is_local(host: &str) -> bool {
    let name = match host.strip_prefix('[') {
        Some(v6) => v6.split(']').next().unwrap_or_default(),
        None => host.split(':').next().unwrap_or_default(),
    };
    name.eq_ignore_ascii_case("localhost")
        || name.parse::<IpAddr>().is_ok_and(|ip| ip.is_loopback())
}

fn written(from: http::Response) -> Response<Full<Bytes>> {
    let mut to = Response::new(Full::new(Bytes::from(from.body)));
    *to.status_mut() =
        StatusCode::from_u16(from.status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    for (name, value) in from.headers {
        if let (Ok(name), Ok(value)) = (
            HeaderName::try_from(name.as_str()),
            HeaderValue::try_from(value.as_str()),
        ) {
            to.headers_mut().append(name, value);
        }
    }
    to
}

#[cfg(test)]
mod tests {
    use super::is_local;

    #[test]
    fn only_this_machine_is_a_local_host() {
        for yes in ["localhost", "LocalHost:8765", "127.0.0.1:1", "[::1]:8765"] {
            assert!(is_local(yes), "{yes}");
        }
        for no in ["evil.example", "127.0.0.1.evil.example", "10.0.0.1", ""] {
            assert!(!is_local(no), "{no}");
        }
    }
}
