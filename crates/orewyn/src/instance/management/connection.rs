//! One management client: requests in, answered in order, through a bounded
//! queue to a writer of its own. A client that does not read is disconnected.

use crate::clock;
use crate::instance::logging::follow::{Follower, quietly};
use std::sync::Arc;
use std::time::Duration;

use crate::model::Notice;
use crate::model::access::Change;
use crate::net::jsonrpc::{Item, Message as Rpc, read, response};
use futures_util::{SinkExt as _, StreamExt as _};
use serde_json::Value;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{broadcast, mpsc};
use tokio_tungstenite::WebSocketStream;
use tokio_tungstenite::tungstenite::error::{CapacityError, Error};
use tokio_tungstenite::tungstenite::protocol::frame::coding::CloseCode;
use tokio_tungstenite::tungstenite::protocol::{CloseFrame, Message};
use tokio_util::sync::CancellationToken;

use super::{Links, dispatch, notifications, server};

/// Responses that wait for a client to read them.
const QUEUE: usize = 4;
/// How often a client is pinged. One that sends nothing, not even a pong,
/// for [`SILENCE`] is gone.
const PING: Duration = Duration::from_secs(30);
const SILENCE: Duration = Duration::from_secs(90);
/// Time for one message to leave.
const WRITE_TIMEOUT: Duration = Duration::from_secs(10);

fn close(code: CloseCode, reason: &'static str) -> Message {
    Message::Close(Some(CloseFrame {
        code,
        reason: reason.into(),
    }))
}

async fn answer(links: &Links, item: Item) -> Option<Value> {
    match item {
        Item::Call(mut call) => {
            let id = call.id.take();
            tracing::debug!(rpc.method = %call.method, "management call");
            let outcome = dispatch::run(links, call).await;
            id.map(|id| response(&id, outcome))
        }
        Item::Answer(value) => Some(value),
        Item::Silent => None,
    }
}

/// What to send for one text message, and whether to go on.
async fn handle(links: &Links, text: &str) -> (Option<Message>, bool) {
    let reply = match read(text) {
        Rpc::Single(item) => answer(links, item).await,
        Rpc::Batch(items) => {
            let mut all = Vec::new();
            for item in items {
                all.extend(answer(links, item).await);
            }
            Some(Value::Array(all))
        }
        Rpc::Close => return (Some(close(CloseCode::Normal, "Bye")), false),
    };
    (reply.map(|v| Message::text(v.to_string())), true)
}

/// Queues the notifications of one change; false for a client that does not
/// keep up.
async fn tell(
    links: &Links,
    queue: &mpsc::Sender<Message>,
    change: Result<Change, broadcast::error::RecvError>,
) -> bool {
    let Ok(change) = change else {
        let why = close(CloseCode::Again, "Notifications were missed");
        let _ = queue.try_send(why);
        return false;
    };
    for notice in change.iter() {
        let message = if *notice == Notice::Heartbeat {
            let status = server::status(links).await;
            status.ok().map(notifications::heartbeat)
        } else {
            notifications::message(notice)
        };
        let Some(text) = message.map(|m| m.to_string()) else {
            continue;
        };
        if queue
            .send_timeout(Message::text(text), WRITE_TIMEOUT)
            .await
            .is_err()
        {
            return false;
        }
    }
    true
}

/// Serves a client that has connected, until it leaves or `stop` is cancelled.
pub(super) async fn serve<S>(socket: WebSocketStream<S>, links: Links, stop: CancellationToken)
where
    S: AsyncRead + AsyncWrite + Unpin + Send + 'static,
{
    let mut notices = links.access.notices().subscribe();
    let (mut sink, mut source) = socket.split();
    let (queue, mut waiting) = mpsc::channel::<Message>(QUEUE);
    let mut log = Follower::new();
    let mut links = links;
    links.follow = log.handle();
    let writer = tokio::spawn(quietly(async move {
        while let Some(message) = waiting.recv().await {
            let sent = tokio::time::timeout(WRITE_TIMEOUT, sink.send(message)).await;
            if !matches!(sent, Ok(Ok(()))) {
                return;
            }
        }
        let _ = tokio::time::timeout(WRITE_TIMEOUT, sink.close()).await;
    }));
    let clock = Arc::clone(&links.control.clock);
    let mut ping = clock::ticks(PING);
    let mut heard = clock.now();
    loop {
        let next = tokio::select! {
            m = quietly(source.next()) => m,
            _ = ping.tick() => {
                if clock.since(heard) >= SILENCE {
                    break;
                }
                // A full queue means answers are on their way already.
                let _ = queue.try_send(Message::Ping(Vec::new().into()));
                continue;
            }
            () = stop.cancelled() => {
                // What happened before the stop is told first.
                while let Ok(change) = notices.try_recv() {
                    if !tell(&links, &queue, Ok(change)).await {
                        break;
                    }
                }
                let why = close(CloseCode::Away, "The instance stops");
                let _ = queue.send_timeout(why, WRITE_TIMEOUT).await;
                break;
            }
            () = queue.closed() => break,
            told = log.next() => {
                let message = Message::text(notifications::log(told).to_string());
                if queue.send_timeout(message, WRITE_TIMEOUT).await.is_err() {
                    break;
                }
                continue;
            }
            change = notices.recv() => {
                if !tell(&links, &queue, change).await {
                    break;
                }
                continue;
            }
        };
        heard = clock.now();
        let (reply, go_on) = match next {
            Some(Ok(Message::Text(text))) => handle(&links, &text).await,
            // Vanilla ignores binary messages; pings are answered below.
            Some(Ok(_)) => (None, true),
            Some(Err(Error::Capacity(CapacityError::MessageTooLong { .. }))) => {
                (Some(close(CloseCode::Size, "Message too long")), false)
            }
            Some(Err(_)) | None => break,
        };
        if let Some(reply) = reply
            && queue.send_timeout(reply, WRITE_TIMEOUT).await.is_err()
        {
            break;
        }
        if !go_on {
            break;
        }
    }
    drop(queue);
    let _ = writer.await;
}
