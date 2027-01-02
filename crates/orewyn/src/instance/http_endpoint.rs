//! Enough HTTP to answer one `GET` for each connection: the metrics endpoint and
//! the health listener. Both have these bounds.

use std::time::Duration;

use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::{TcpListener, TcpStream};
use tokio_util::sync::CancellationToken;
use tokio_util::task::TaskTracker;

use crate::instance::admin::accept;
use crate::instance::local_host::is_local;
use crate::net::places::Places;

/// Most connections at once.
const MAX_CONNECTIONS: usize = 16;
/// Most connections at once from one address, so that it cannot keep the others out.
const MAX_CONNECTIONS_PER_ADDRESS: usize = 4;
/// Largest request.
const MAX_REQUEST: usize = 8 * 1024;
/// Time for a whole request and answer.
const TIMEOUT: Duration = Duration::from_secs(5);

/// What a request is answered with.
pub(crate) struct Response {
    /// The status line after the version, such as `200 OK`.
    pub(crate) status: &'static str,
    /// The `Content-Type` header.
    pub(crate) content_type: &'static str,
    /// The body.
    pub(crate) body: String,
}

impl Response {
    /// A plain text answer.
    pub(crate) fn text(status: &'static str, body: impl Into<String>) -> Self {
        Self {
            status,
            content_type: "text/plain; charset=utf-8",
            body: body.into(),
        }
    }
}

/// Answers each connection to `listener` with what `respond` makes of its
/// request, until `stop` is cancelled.
pub(crate) async fn serve<R, F>(
    listener: TcpListener,
    stop: CancellationToken,
    tasks: TaskTracker,
    respond: R,
) where
    R: Fn(Vec<u8>) -> F + Clone + Send + 'static,
    F: Future<Output = Response> + Send + 'static,
{
    // A listener whose address is unknown is checked as one on localhost.
    let local_only = listener.local_addr().map_or(true, |a| a.ip().is_loopback());
    let places = Places::new(MAX_CONNECTIONS, MAX_CONNECTIONS_PER_ADDRESS);
    while let Some((stream, peer)) = accept(&listener, &stop).await {
        let Some(place) = places.take(peer.ip()) else {
            continue;
        };
        let respond = respond.clone();
        tasks.spawn(async move {
            let _ = tokio::time::timeout(TIMEOUT, answer(stream, respond, local_only)).await;
            drop(place);
        });
    }
}

async fn answer<R, F>(mut stream: TcpStream, respond: R, local_only: bool) -> std::io::Result<()>
where
    R: Fn(Vec<u8>) -> F,
    F: Future<Output = Response>,
{
    let mut request = Vec::new();
    let mut buf = [0; 1024];
    while !request.windows(4).any(|w| w == b"\r\n\r\n") && request.len() < MAX_REQUEST {
        let n = stream.read(&mut buf).await?;
        if n == 0 {
            break;
        }
        request.extend_from_slice(buf.get(..n).unwrap_or_default());
    }
    let response = if local_only && !names_this_machine(&request) {
        Response::text("403 Forbidden", "Host must name this machine\n")
    } else {
        respond(request).await
    };
    let head = format!(
        "HTTP/1.1 {}\r\nContent-Type: {}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        response.status,
        response.content_type,
        response.body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(response.body.as_bytes()).await?;
    stream.shutdown().await
}

/// Whether the headers are complete and no `Host` among them names another
/// machine. A request without one is not from a web page.
fn names_this_machine(request: &[u8]) -> bool {
    let Some(end) = request.windows(4).position(|w| w == b"\r\n\r\n") else {
        return false;
    };
    let head = request.get(..end).unwrap_or_default();
    head.split(|&b| b == b'\n')
        .skip(1)
        .filter_map(|line| {
            let colon = line.iter().position(|&b| b == b':')?;
            let (name, value) = line.split_at_checked(colon)?;
            name.eq_ignore_ascii_case(b"host")
                .then(|| value.get(1..).unwrap_or_default())
        })
        .all(|value| std::str::from_utf8(value).is_ok_and(|v| is_local(v.trim())))
}
