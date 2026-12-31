//! The frames of the send queue, joined into writes of one TLS record.

use std::time::Duration;

use bytes::Bytes;
use tokio::io::{AsyncWrite, AsyncWriteExt as _};
use tokio::sync::{OwnedSemaphorePermit, mpsc};

use super::Queued;
use crate::net::link::error::LinkError;
use crate::net::link::frame;

/// The bytes joined into one write: what one TLS record holds.
const WRITE_SIZE: usize = 16 * 1024;

/// The frames that are joined into one write, and the share of the queue's
/// byte budget that they hold until they are written.
pub(super) struct Batch {
    bytes: Vec<u8>,
    budget: Option<OwnedSemaphorePermit>,
}

impl Batch {
    pub(super) fn new() -> Self {
        Self {
            bytes: Vec::with_capacity(WRITE_SIZE),
            budget: None,
        }
    }

    /// Writes `next` and every message already queued behind it, then flushes.
    /// One `timeout` covers each write of a full batch and of its end.
    pub(super) async fn write(
        &mut self,
        stream: &mut (impl AsyncWrite + Unpin),
        queue: &mut mpsc::Receiver<Queued>,
        mut next: (Bytes, Option<OwnedSemaphorePermit>),
        timeout: Duration,
    ) -> Result<(), LinkError> {
        loop {
            let (message, budget) = next;
            let header = frame::header(message.len());
            self.add(stream, &header, timeout).await?;
            self.add(stream, &message, timeout).await?;
            self.hold(budget);
            match queue.try_recv() {
                Ok((message, budget)) => next = (message, Some(budget)),
                Err(_) => break,
            }
        }
        within(timeout, async {
            self.put(stream).await?;
            stream.flush().await
        })
        .await
    }

    fn hold(&mut self, budget: Option<OwnedSemaphorePermit>) {
        match (&mut self.budget, budget) {
            (Some(held), Some(budget)) => held.merge(budget),
            (held @ None, budget) => *held = budget,
            (Some(_), None) => {}
        }
    }

    /// Adds `data` and writes each batch that it fills. The whole records of a
    /// long message go out from where they are, without a copy.
    async fn add(
        &mut self,
        stream: &mut (impl AsyncWrite + Unpin),
        data: &[u8],
        timeout: Duration,
    ) -> Result<(), LinkError> {
        let room = WRITE_SIZE.saturating_sub(self.bytes.len());
        let (head, rest) = data.split_at(room.min(data.len()));
        self.bytes.extend_from_slice(head);
        if self.bytes.len() < WRITE_SIZE {
            return Ok(());
        }
        let (whole, tail) = rest.split_at(rest.len() - rest.len() % WRITE_SIZE);
        within(timeout, async {
            stream.write_all(&self.bytes).await?;
            stream.write_all(whole).await
        })
        .await?;
        // Every message held for is written; what stays fits in the batch.
        self.budget = None;
        self.bytes.clear();
        self.bytes.extend_from_slice(tail);
        Ok(())
    }

    /// Writes what the batch holds and gives its budget back.
    async fn put(&mut self, stream: &mut (impl AsyncWrite + Unpin)) -> std::io::Result<()> {
        stream.write_all(&self.bytes).await?;
        self.bytes.clear();
        self.budget = None;
        Ok(())
    }
}

async fn within(
    timeout: Duration,
    write: impl Future<Output = std::io::Result<()>>,
) -> Result<(), LinkError> {
    tokio::time::timeout(timeout, write)
        .await
        .map_err(|_| LinkError::Timeout("write"))??;
    Ok(())
}
