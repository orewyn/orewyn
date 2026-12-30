//! The two tasks of a link.

use std::sync::Arc;

use bytes::BytesMut;
use tokio::io::{AsyncRead, AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio_util::sync::CancellationToken;

use super::Queued;
use crate::net::link::error::LinkError;
use crate::net::link::frame;
use crate::net::link::limits::Limits;
use crate::net::link::revocation::Revocations;

/// Room made for each read.
const READ_SIZE: usize = 16 * 1024;

type Slot = Option<Arc<OwnedSemaphorePermit>>;

/// What ends a link from outside: the revocation of the peer's certificate.
#[derive(Clone)]
pub(super) struct Watch {
    pub(super) revocations: Arc<Revocations>,
    pub(super) serial: Vec<u8>,
}

/// Writes the queue to the stream, with keep-alives while it is empty, until
/// every sender is gone.
pub(super) async fn write(
    mut stream: impl AsyncWrite + Unpin,
    watch: Watch,
    mut queue: mpsc::Receiver<Queued>,
    limits: Limits,
    failed: CancellationToken,
    _slot: Slot,
) {
    let work = async {
        loop {
            let next = tokio::time::timeout(limits.idle_timeout / 3, queue.recv()).await;
            let (message, budget) = match next {
                Ok(Some((message, budget))) => (message, Some(budget)),
                Ok(None) => break,
                Err(_) => (Vec::new(), None),
            };
            let flush = queue.is_empty();
            let write = async {
                stream.write_all(&frame::header(message.len())).await?;
                stream.write_all(&message).await?;
                if flush {
                    stream.flush().await?;
                }
                Ok::<_, std::io::Error>(())
            };
            tokio::time::timeout(limits.write_timeout, write)
                .await
                .map_err(|_| LinkError::Timeout("write"))??;
            drop(budget);
        }
        tokio::time::timeout(limits.write_timeout, stream.shutdown())
            .await
            .map_err(|_| LinkError::Timeout("close"))??;
        Ok::<_, LinkError>(())
    };
    tokio::select! {
        () = watch.revocations.revoked(&watch.serial) => failed.cancel(),
        () = failed.cancelled() => {}
        result = work => if let Err(e) = result {
            tracing::debug!(exception.message = %e, "link write ended");
            failed.cancel();
        }
    }
}

/// Reads frames into the queue until the peer closes, the link fails or the
/// receiver is gone. A full queue stops the reading.
pub(super) async fn read(
    mut stream: impl AsyncRead + Unpin,
    mut buf: BytesMut,
    queue: mpsc::Sender<Result<Queued, LinkError>>,
    watch: Watch,
    limits: Limits,
    failed: CancellationToken,
    _slot: Slot,
) {
    let budget = Arc::new(Semaphore::new(limits.queue_bytes));
    let work = async {
        loop {
            while let Some(message) = frame::decode(&mut buf, limits.max_frame)? {
                if message.is_empty() {
                    continue;
                }
                let size = u32::try_from(message.len()).unwrap_or(u32::MAX);
                let permit = Arc::clone(&budget)
                    .acquire_many_owned(size)
                    .await
                    .map_err(|_| LinkError::Closed)?;
                if queue.send(Ok((message, permit))).await.is_err() {
                    return Ok(());
                }
            }
            // Without room, `read_buf` would read a few bytes at a time.
            buf.reserve(READ_SIZE);
            let n = tokio::time::timeout(limits.idle_timeout, stream.read_buf(&mut buf))
                .await
                .map_err(|_| LinkError::Timeout("nothing from the peer"))??;
            if n == 0 {
                // A clean close; TLS reports a cut connection as an error.
                return if buf.is_empty() {
                    Ok(())
                } else {
                    Err(LinkError::Closed)
                };
            }
        }
    };
    let ended = tokio::select! {
        () = watch.revocations.revoked(&watch.serial) => Ok(()),
        // The receiver is gone: no one wants what comes.
        () = queue.closed() => Ok(()),
        () = failed.cancelled() => Err(LinkError::Closed),
        result = work => result,
    };
    // Asked here, whatever ended the link: the list changes before it wakes its
    // waiters, one at a time, so the writer can end the link first.
    let ended = if watch.revocations.revokes(&watch.serial) {
        Err(LinkError::PeerRefused(
            "its certificate is revoked".to_owned(),
        ))
    } else {
        ended
    };
    if let Err(e) = ended {
        failed.cancel();
        let _ = queue.send(Err(e)).await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The writer can end the link for a revocation before the reader is woken
    /// for it: the list wakes its waiters one at a time.
    #[tokio::test]
    async fn a_revoked_link_says_so_before_the_reader_is_woken() {
        let (stream, _peer) = tokio::io::duplex(64);
        let (queue, mut ended) = mpsc::channel(1);
        let watch = Watch {
            revocations: Revocations::none(),
            serial: vec![1],
        };
        let failed = CancellationToken::new();
        let reader = tokio::spawn(read(
            stream,
            BytesMut::new(),
            queue,
            watch.clone(),
            Limits::default(),
            failed.clone(),
            None,
        ));
        tokio::task::yield_now().await;
        watch.revocations.revoke_unannounced(&watch.serial);
        failed.cancel();
        reader.await.unwrap();
        let ended = ended.recv().await.unwrap().map(|(message, _)| message);
        assert!(matches!(ended, Err(LinkError::PeerRefused(_))), "{ended:?}");
    }
}
