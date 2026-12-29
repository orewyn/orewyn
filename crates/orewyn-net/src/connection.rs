//! One client connection: frames in, frames out.

use std::net::SocketAddr;
use std::time::Duration;

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

use crate::net::cipher::{self, Decrypt, Encrypt, StreamKeys};
use crate::net::error::NetError;
use crate::net::frame;

/// The most capacity the write buffer keeps between flushes: a burst of
/// chunks must not stay allocated for the life of the connection.
const KEEP_OUT: usize = 64 * 1024;

/// How long [`Connection::shutdown_and_drain`] waits for the peer to close.
const LINGER: Duration = Duration::from_secs(1);

/// Settings for every connection.
#[derive(Debug, Clone, Copy)]
pub struct ConnectionConfig {
    /// How long one write may take before the client counts as too slow.
    pub write_timeout: Duration,
}

impl Default for ConnectionConfig {
    fn default() -> Self {
        Self {
            write_timeout: Duration::from_secs(30),
        }
    }
}

/// A client connection that reads and writes whole frames.
///
/// [`Connection::read_frame`] is cancel-safe: if its future is dropped, no
/// bytes are lost, so it can be used in `tokio::select!`.
pub struct Connection {
    reader: OwnedReadHalf,
    writer: OwnedWriteHalf,
    buf: BytesMut,
    /// Frames that wait for the next flush, encrypted already.
    out: Vec<u8>,
    /// A write of `out` started and was not seen to end.
    writing: bool,
    decrypt: Option<Decrypt>,
    encrypt: Option<Encrypt>,
    threshold: Option<usize>,
    /// The longest frame the peer may send in the current state.
    max_frame: usize,
    peer: SocketAddr,
    config: ConnectionConfig,
}

impl Connection {
    /// Wraps a connected socket.
    #[must_use]
    pub fn new(stream: TcpStream, peer: SocketAddr, config: ConnectionConfig) -> Self {
        let _ = stream.set_nodelay(true);
        let (reader, writer) = stream.into_split();
        Self {
            reader,
            writer,
            buf: BytesMut::with_capacity(4096),
            out: Vec::new(),
            writing: false,
            decrypt: None,
            encrypt: None,
            threshold: None,
            max_frame: frame::MAX_FRAME,
            peer,
            config,
        }
    }

    /// The client's address.
    #[must_use]
    pub const fn peer(&self) -> SocketAddr {
        self.peer
    }

    /// Reads the next frame and returns its payload: packet ID and body,
    /// decrypted and decompressed.
    ///
    /// # Errors
    ///
    /// Fails if the socket fails or closes, or the frame is malformed or
    /// over a limit.
    pub async fn read_frame(&mut self) -> Result<Vec<u8>, NetError> {
        loop {
            if let Some(payload) = self.buffered_frame()? {
                return Ok(payload);
            }
            let start = self.buf.len();
            let n = self.reader.read_buf(&mut self.buf).await?;
            if n == 0 {
                return Err(NetError::Closed);
            }
            crate::net::counters::read(n);
            if let (Some(d), Some(new)) = (self.decrypt.as_mut(), self.buf.get_mut(start..)) {
                d.apply(new);
            }
        }
    }

    /// The next frame if it has arrived already, without waiting: after
    /// [`Connection::read_frame`], this takes the frames that came with it,
    /// so that one wake-up handles all of them.
    ///
    /// # Errors
    ///
    /// Fails if the frame is malformed or over a limit.
    pub fn buffered_frame(&mut self) -> Result<Option<Vec<u8>>, NetError> {
        let frame = frame::decode_within(&mut self.buf, self.threshold, self.max_frame)?;
        if frame.is_some() {
            crate::net::counters::frame_in();
        }
        Ok(frame)
    }

    /// Writes one frame around `payload` (packet ID and body), with the
    /// frames that wait.
    ///
    /// # Errors
    ///
    /// Fails if the socket fails or the write takes longer than the write timeout.
    pub async fn write_frame(&mut self, payload: &[u8]) -> Result<(), NetError> {
        self.queue_frame(payload);
        self.flush().await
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

    /// Refuses inbound frames over `max` bytes from now on, by their length
    /// prefix: a state whose packets are short sets a low limit. Never above
    /// [`frame::MAX_FRAME`].
    pub fn set_frame_limit(&mut self, max: usize) {
        self.max_frame = max.min(frame::MAX_FRAME);
    }

    /// Compresses payloads of at least `threshold` bytes from now on, in both directions.
    pub const fn enable_compression(&mut self, threshold: usize) {
        self.threshold = Some(threshold);
    }

    /// Encrypts both directions from now on. Bytes already read but not
    /// yet framed are decrypted too.
    pub fn enable_encryption(&mut self, keys: &StreamKeys) {
        let (encrypt, mut decrypt) = cipher::pair(keys);
        decrypt.apply(&mut self.buf);
        self.encrypt = Some(encrypt);
        self.decrypt = Some(decrypt);
    }

    /// Flushes and closes the write side, so the peer reads everything
    /// sent so far and then the end of the stream.
    pub async fn shutdown(&mut self) {
        // Queued frames belong to "everything sent so far".
        let _ = self.flush().await;
        let _ = tokio::time::timeout(self.config.write_timeout, self.writer.shutdown()).await;
    }

    /// [`Connection::shutdown`], then reads and drops what the peer still sends
    /// until it closes, for at most [`LINGER`]. Use it after a disconnect reason:
    /// a socket that is closed with unread or late bytes resets the connection,
    /// and the reset can destroy the reason before the peer reads it.
    pub async fn shutdown_and_drain(&mut self) {
        self.shutdown().await;
        let drain = async {
            let mut sink = [0_u8; 4096];
            while matches!(self.reader.read(&mut sink).await, Ok(n) if n > 0) {}
        };
        let _ = tokio::time::timeout(LINGER, drain).await;
    }

    /// Shuts down the write side and drops the connection.
    pub async fn close(mut self) {
        self.shutdown().await;
    }
}
