//! The metrics endpoint: enough HTTP to answer `GET /metrics`.

use std::sync::Arc;
use std::time::Duration;

use crate::kernel::KernelStats;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::{AllocStats, prometheus};
use crate::instance::places::Places;

/// Most scrapes at once.
const MAX_CONNECTIONS: usize = 16;
/// Most scrapes at once from one address, so that it cannot keep the monitoring out.
const MAX_CONNECTIONS_PER_ADDRESS: usize = 4;
/// Largest request.
const MAX_REQUEST: usize = 8 * 1024;
/// Time for a whole request and answer.
const TIMEOUT: Duration = Duration::from_secs(5);

/// Serves `/metrics` until `stop` is cancelled.
pub(crate) async fn serve(
    listener: TcpListener,
    stats: Arc<KernelStats>,
    alloc: AllocStats,
    stop: CancellationToken,
    tasks: TaskTracker,
) {
    let places = Places::new(MAX_CONNECTIONS, MAX_CONNECTIONS_PER_ADDRESS);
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
        let stats = Arc::clone(&stats);
        tasks.spawn(async move {
            let _ = tokio::time::timeout(TIMEOUT, answer(stream, &stats, alloc)).await;
            drop(place);
        });
    }
}

async fn answer(
    mut stream: TcpStream,
    stats: &KernelStats,
    alloc: AllocStats,
) -> std::io::Result<()> {
    let mut request = Vec::new();
    let mut buf = [0; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < MAX_REQUEST {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        request.extend_from_slice(buf.get(..n).unwrap_or_default());
    }
    let (code, body) = if request.starts_with(b"GET /metrics ") {
        ("200 OK", prometheus::render(stats, alloc))
    } else {
        ("404 Not Found", "only /metrics is served\n".to_owned())
    };
    let head = format!(
        "HTTP/1.1 {code}\r\nContent-Type: text/plain; version=0.0.4; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body.as_bytes()).await?;
    stream.shutdown().await
}
