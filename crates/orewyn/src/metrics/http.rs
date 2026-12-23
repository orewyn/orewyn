//! The metrics endpoint: enough HTTP to answer `GET /metrics`.

use std::sync::Arc;
use std::time::Duration;

use orewyn_kernel::KernelStats;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Semaphore;
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use super::{AllocStats, prometheus};

/// Most scrapes at once.
const MAX_CONNECTIONS: usize = 16;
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
    let slots = Arc::new(Semaphore::new(MAX_CONNECTIONS));
    loop {
        let accepted = tokio::select! {
            a = listener.accept() => a,
            () = stop.cancelled() => return,
        };
        let Ok((stream, _)) = accepted else {
            tokio::time::sleep(Duration::from_millis(100)).await;
            continue;
        };
        let Ok(slot) = Arc::clone(&slots).try_acquire_owned() else {
            continue;
        };
        let stats = Arc::clone(&stats);
        tasks.spawn(async move {
            let _ = tokio::time::timeout(TIMEOUT, answer(stream, &stats, alloc)).await;
            drop(slot);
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
