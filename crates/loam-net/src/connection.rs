//! One client connection: frames in, frames out.

use std::net::SocketAddr;
use std::time::Duration;

use bytes::BytesMut;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};

use crate::cipher::{self, Decrypt, Encrypt, StreamKeys};
use crate::error::NetError;
use crate::frame;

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
    decrypt: Option<Decrypt>,
    encrypt: Option<Encrypt>,
    threshold: Option<usize>,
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
            decrypt: None,
            encrypt: None,
            threshold: None,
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
            if let Some(payload) = frame::decode(&mut self.buf, self.threshold)? {
                crate::counters::frame_in();
                return Ok(payload);
            }
            let start = self.buf.len();
            let n = self.reader.read_buf(&mut self.buf).await?;
            if n == 0 {
                return Err(NetError::Closed);
            }
            crate::counters::read(n);
            if let (Some(d), Some(new)) = (self.decrypt.as_mut(), self.buf.get_mut(start..)) {
                d.apply(new);
            }
        }
    }

    /// Writes one frame around `payload` (packet ID and body).
    ///
    /// # Errors
    ///
    /// Fails if the socket fails or the write takes longer than the write timeout.
    pub async fn write_frame(&mut self, payload: &[u8]) -> Result<(), NetError> {
        let mut bytes = frame::encode(payload, self.threshold);
        if let Some(e) = self.encrypt.as_mut() {
            e.apply(&mut bytes);
        }
        let timeout = self.config.write_timeout;
        tokio::time::timeout(timeout, self.writer.write_all(&bytes))
            .await
            .map_err(|_| NetError::WriteTimeout(timeout))??;
        crate::counters::written(bytes.len());
        Ok(())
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
