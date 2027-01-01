//! The write buffer of a connection: frames are queued, then leave in one write.

use tokio::io::AsyncWriteExt;

use super::Connection;
use crate::net::error::NetError;
use crate::net::frame;

/// The most capacity the write buffer keeps between flushes: a burst of
/// chunks must not stay allocated for the life of the connection.
const KEEP_OUT: usize = 64 * 1024;

impl Connection {
    /// Makes room for `bytes` more of queued frames, so that a large batch
    /// allocates once instead of growing the buffer by doubling.
    pub fn reserve(&mut self, bytes: usize) {
        self.out.reserve(bytes);
    }

    /// Frames `payload` and keeps it for the next [`Connection::flush`], so
    /// that several frames leave in one write.
    pub fn queue_frame(&mut self, payload: &[u8]) {
        let start = self.out.len();
        frame::encode_into(&mut self.out, payload, self.threshold);
        self.seal(start);
    }

    /// Keeps a frame that [`frame::encode`] built for the next flush: the
    /// way to compress a packet once and send it to many clients. The frame
    /// must be built with this connection's compression threshold.
    pub fn queue_encoded(&mut self, frame: &[u8]) {
        let start = self.out.len();
        self.out.extend_from_slice(frame);
        self.seal(start);
    }

    /// Encrypts what was queued from `start` on.
    fn seal(&mut self, start: usize) {
        crate::net::counters::frames_out(self.out.get(start..).unwrap_or_default());
        if let (Some(e), Some(new)) = (self.encrypt.as_mut(), self.out.get_mut(start..)) {
            e.apply(new);
        }
    }

    /// The bytes that wait for the next flush.
    #[must_use]
    pub const fn queued(&self) -> usize {
        self.out.len()
    }

    /// Whether `payload` can go out in a frame: without compression it must
    /// not be longer than a frame.
    #[must_use]
    pub const fn can_frame(&self, payload: &[u8]) -> bool {
        self.threshold.is_some() || payload.len() < frame::MAX_FRAME
    }

    /// Writes the queued frames in one write.
    ///
    /// # Errors
    ///
    /// Fails if the socket fails or the write takes longer than the write
    /// timeout. The queued frames are dropped then: the stream is broken.
    pub async fn flush(&mut self) -> Result<(), NetError> {
        // A dropped flush may have written a part: writing the rest again
        // would corrupt the stream, so nothing more goes out.
        if self.writing {
            self.out.clear();
            return Err(NetError::Closed);
        }
        if self.out.is_empty() {
            return Ok(());
        }
        let timeout = self.config.write_timeout;
        self.writing = true;
        let written = tokio::time::timeout(timeout, self.writer.write_all(&self.out)).await;
        self.writing = false;
        let len = self.out.len();
        if self.out.capacity() > KEEP_OUT {
            self.out = Vec::new();
        } else {
            self.out.clear();
        }
        written.map_err(|_| NetError::WriteTimeout(timeout))??;
        crate::net::counters::written(len);
        Ok(())
    }
}
