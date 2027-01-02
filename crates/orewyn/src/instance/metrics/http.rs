//! The metrics endpoint: `GET /metrics`.

use ::prometheus::Registry;
use anyhow::Context as _;
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::prometheus;
use crate::config::Config;
use crate::instance::http_endpoint::{self, Response};

/// Binds the endpoint if the config turns it on, so that a taken port stops the start.
pub(crate) async fn bind(config: &Config) -> anyhow::Result<Option<TcpListener>> {
    let Some(addr) = config.metrics else {
        return Ok(None);
    };
    let listener = TcpListener::bind(addr)
        .await
        .with_context(|| format!("binding the metrics endpoint to {addr}"))?;
    Ok(Some(listener))
}

/// Serves `/metrics` until `stop` is cancelled.
pub(super) async fn serve(
    listener: TcpListener,
    registry: Registry,
    stop: CancellationToken,
    tasks: TaskTracker,
) {
    http_endpoint::serve(listener, stop, tasks, move |request| {
        std::future::ready(answer(&request, &registry))
    })
    .await;
}

fn answer(request: &[u8], registry: &Registry) -> Response {
    if !request.starts_with(b"GET /metrics ") {
        return Response::text("404 Not Found", "only /metrics is served\n");
    }
    match prometheus::render(registry) {
        Ok(body) => Response {
            status: "200 OK",
            content_type: "text/plain; version=0.0.4; charset=utf-8",
            body,
        },
        Err(e) => Response::text("500 Internal Server Error", format!("{e}\n")),
    }
}
