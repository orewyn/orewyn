//! The HTTP listener of the plugins: it reads a request within its limits,
//! hands it to the kernel and writes the response that a plugin gives
//! ([ADR-0232](../../../../docs/adr/ADR-0232-plugins-serve-http-through-the-instance.md)).
//! A plugin never holds a socket.

mod exchange;
#[cfg(any(test, feature = "bench"))]
pub(in crate::instance) mod fuzz;

use std::convert::Infallible;
use std::net::SocketAddr;
use std::sync::Arc;
use std::time::Duration;

use crate::model::EdgeLink;
use crate::net::places::Places;
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper_util::rt::{TokioIo, TokioTimer};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::net::TcpListener;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use exchange::Exchange;

/// Most connections at once.
const MAX_CONNECTIONS: usize = 64;
/// Time to send the headers of a request.
const HEADER_TIMEOUT: Duration = Duration::from_secs(10);
/// Time for a whole connection: it carries one request.
const CONNECTION_TIMEOUT: Duration = Duration::from_secs(60);
/// Most bytes of the request line and headers.
const MAX_HEAD: usize = 16 * 1024;

/// Serves until `stop` is cancelled.
pub(crate) async fn serve(
    listener: TcpListener,
    address: SocketAddr,
    per_address: usize,
    link: EdgeLink,
    stop: CancellationToken,
    tasks: TaskTracker,
) {
    let exchange = Arc::new(Exchange {
        link,
        local_only: address.ip().is_loopback(),
    });
    let places = Places::new(MAX_CONNECTIONS, per_address);
    loop {
        let accepted = tokio::select! {
            a = listener.accept() => a,
            () = stop.cancelled() => return,
        };
        let Ok((stream, peer)) = accepted else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        let Some(place) = places.take(peer.ip()) else {
            continue;
        };
        let (exchange, stop) = (Arc::clone(&exchange), stop.clone());
        tasks.spawn(async move {
            tokio::select! {
                () = connection(stream, exchange) => {}
                () = stop.cancelled() => {}
            }
            drop(place);
        });
    }
}

async fn connection<S>(stream: S, exchange: Arc<Exchange>)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let service = service_fn(move |request| {
        let exchange = Arc::clone(&exchange);
        async move { Ok::<_, Infallible>(exchange.answer(request).await) }
    });
    // ponytail: one request for each connection; keep-alive when a client needs it.
    let served = http1::Builder::new()
        .timer(TokioTimer::new())
        .header_read_timeout(HEADER_TIMEOUT)
        .max_buf_size(MAX_HEAD)
        .keep_alive(false)
        .serve_connection(TokioIo::new(stream), service);
    match tokio::time::timeout(CONNECTION_TIMEOUT, served).await {
        Ok(Err(e)) => tracing::debug!(exception.message = %e, "HTTP connection ended"),
        Err(_) => tracing::debug!("HTTP connection timed out"),
        Ok(Ok(())) => {}
    }
}
