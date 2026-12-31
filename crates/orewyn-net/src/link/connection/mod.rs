//! An open link: a sending and a receiving half over bounded queues.

mod batch;
#[cfg(test)]
mod model;
mod pump;

use std::sync::Arc;

use bytes::{Bytes, BytesMut};
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{OwnedSemaphorePermit, Semaphore, mpsc};
use tokio_util::sync::CancellationToken;

use crate::net::link::error::LinkError;
use crate::net::link::handshake::Version;
use crate::net::link::limits::Limits;
use crate::net::link::name::Peer;
use crate::net::link::revocation::Revocations;

/// A queued message and its share of the queue's byte budget.
type Queued = (Bytes, OwnedSemaphorePermit);

/// An open link to one instance. [`Link::split`] gives the two halves.
///
/// A task reads and a task writes. The writer ends after every
/// [`LinkSender`] is dropped and the queue is written; the reader ends when
/// the [`LinkReceiver`] is dropped. A failure ends both, and so does the
/// revocation of the peer's certificate.
pub struct Link {
    peer: Peer,
    version: Version,
    sender: LinkSender,
    receiver: LinkReceiver,
}

impl Link {
    /// Starts the tasks on a stream that has done its handshake. `buf` holds
    /// bytes already read past the handshake.
    pub(crate) fn start(
        stream: impl AsyncRead + AsyncWrite + Send + 'static,
        buf: BytesMut,
        peer: Peer,
        revocations: Arc<Revocations>,
        version: Version,
        limits: Limits,
        permit: Option<OwnedSemaphorePermit>,
    ) -> Self {
        let (read, write) = tokio::io::split(stream);
        let (out_tx, out_rx) = mpsc::channel(limits.queue_len);
        let (in_tx, in_rx) = mpsc::channel(limits.queue_len);
        let failed = CancellationToken::new();
        // The listener's slot is free when both tasks have ended.
        let permit = permit.map(Arc::new);
        let watch = pump::Watch {
            revocations,
            serial: peer.serial.clone(),
        };
        tokio::spawn(pump::write(
            write,
            watch.clone(),
            out_rx,
            limits,
            failed.clone(),
            permit.clone(),
        ));
        tokio::spawn(pump::read(read, buf, in_tx, watch, limits, failed, permit));
        Self {
            peer,
            version,
            sender: LinkSender {
                queue: out_tx,
                budget: Arc::new(Semaphore::new(limits.queue_bytes)),
                max_frame: limits.max_frame,
                version,
            },
            receiver: LinkReceiver { queue: in_rx },
        }
    }

    /// The instance at the other end.
    #[must_use]
    pub const fn peer(&self) -> &Peer {
        &self.peer
    }

    /// The message version that both sides speak.
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    /// The two halves, for separate tasks.
    #[must_use]
    pub fn split(self) -> (LinkSender, LinkReceiver) {
        (self.sender, self.receiver)
    }
}

/// Why [`LinkSender::try_send`] did not queue a message.
#[derive(Debug, thiserror::Error)]
pub enum TrySendError {
    /// The queue is full: the peer is slow. Wait, drop or disconnect.
    #[error("the send queue is full")]
    Full,
    /// The message or the link cannot be used.
    #[error(transparent)]
    Link(#[from] LinkError),
}

/// Queues messages for the peer. Clones share one queue.
#[derive(Clone)]
pub struct LinkSender {
    queue: mpsc::Sender<Queued>,
    budget: Arc<Semaphore>,
    max_frame: usize,
    version: Version,
}

impl LinkSender {
    /// The message version of the link, as [`Link::version`].
    #[must_use]
    pub const fn version(&self) -> Version {
        self.version
    }

    fn size(&self, message: &[u8]) -> Result<u32, LinkError> {
        let len = message.len();
        u32::try_from(len)
            .ok()
            .filter(|_| len > 0 && len <= self.max_frame)
            .ok_or(LinkError::BadMessageLength {
                len,
                max: self.max_frame,
            })
    }

    /// Queues a message, waiting while the queue is full. A queued message is
    /// not yet a delivered one: a link that fails drops its queue.
    ///
    /// # Errors
    ///
    /// Fails on an empty or too long message and on a closed link.
    pub async fn send(&self, message: impl Into<Bytes>) -> Result<(), LinkError> {
        let message = message.into();
        let size = self.size(&message)?;
        let budget = Arc::clone(&self.budget).acquire_many_owned(size);
        let permit = tokio::select! {
            p = budget => p.map_err(|_| LinkError::Closed)?,
            () = self.queue.closed() => return Err(LinkError::Closed),
        };
        self.queue
            .send((message, permit))
            .await
            .map_err(|_| LinkError::Closed)
    }

    /// Queues a message if there is room now.
    ///
    /// # Errors
    ///
    /// As [`LinkSender::send`], or [`TrySendError::Full`].
    pub fn try_send(&self, message: impl Into<Bytes>) -> Result<(), TrySendError> {
        let message = message.into();
        let size = self.size(&message)?;
        if self.queue.is_closed() {
            return Err(LinkError::Closed.into());
        }
        let permit = Arc::clone(&self.budget)
            .try_acquire_many_owned(size)
            .map_err(|_| TrySendError::Full)?;
        self.queue.try_send((message, permit)).map_err(|e| match e {
            mpsc::error::TrySendError::Full(_) => TrySendError::Full,
            mpsc::error::TrySendError::Closed(_) => LinkError::Closed.into(),
        })
    }
}

/// Takes the peer's messages in order. Not taking them stops the reading,
/// which makes the peer's queue fill: that is the backpressure.
pub struct LinkReceiver {
    queue: mpsc::Receiver<Result<Queued, LinkError>>,
}

impl LinkReceiver {
    /// The next message; `None` when the peer closed the link cleanly.
    /// Cancel-safe.
    ///
    /// # Errors
    ///
    /// Gives the failure that ended the link, once. `None` follows.
    pub async fn recv(&mut self) -> Result<Option<Bytes>, LinkError> {
        match self.queue.recv().await {
            Some(next) => next.map(|(message, _)| Some(message)),
            None => Ok(None),
        }
    }
}
