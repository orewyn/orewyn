//! A connection tagged with its protocol state.

use std::marker::PhantomData;
use std::time::Duration;

use loam_net::Connection;
use loam_protocol::marker::Clientbound;
use loam_protocol::{DecodeResult, Packet, read_varint, write_varint};

use crate::error::EdgeError;

/// A connection in state `S`. [`Io::send`] only takes clientbound packets
/// of state `S`, so the compiler rejects a packet sent in the wrong state.
pub struct Io<S> {
    conn: Connection,
    state: PhantomData<S>,
}

impl<S> Io<S> {
    /// Wraps a connection in state `S`.
    pub(crate) const fn new(conn: Connection) -> Self {
        Self {
            conn,
            state: PhantomData,
        }
    }

    /// Sends one packet of this state.
    pub(crate) async fn send<P>(&mut self, packet: &P) -> Result<(), EdgeError>
    where
        P: Packet<StateMarker = S, DirectionMarker = Clientbound>,
    {
        let mut payload = Vec::with_capacity(64);
        write_varint(&mut payload, P::ID);
        packet.encode(&mut payload);
        self.conn.write_frame(&payload).await?;
        Ok(())
    }

    /// Waits up to `timeout` for the next packet and decodes it with
    /// `decode`, the generated `Any::decode` of this state.
    pub(crate) async fn recv<T>(
        &mut self,
        timeout: Duration,
        waiting_for: &'static str,
        decode: fn(i32, &[u8]) -> DecodeResult<T>,
    ) -> Result<T, EdgeError> {
        let frame = tokio::time::timeout(timeout, self.conn.read_frame())
            .await
            .map_err(|_| EdgeError::Timeout {
                waiting_for,
                after: timeout,
            })??;
        parse(&frame, decode)
    }

    /// Waits for the next packet without a timer of its own, for a state
    /// that watches the time itself: a timer for each packet costs more than
    /// the packet.
    pub(crate) async fn next<T>(
        &mut self,
        decode: fn(i32, &[u8]) -> DecodeResult<T>,
    ) -> Result<T, EdgeError> {
        parse(&self.conn.read_frame().await?, decode)
    }

    /// The next packet if it has arrived already.
    pub(crate) fn buffered<T>(
        &mut self,
        decode: fn(i32, &[u8]) -> DecodeResult<T>,
    ) -> Result<Option<T>, EdgeError> {
        match self.conn.buffered_frame()? {
            Some(frame) => parse(&frame, decode).map(Some),
            None => Ok(None),
        }
    }

    /// Compresses packets of at least `threshold` bytes from now on.
    pub(crate) fn enable_compression(&mut self, threshold: usize) {
        self.conn.enable_compression(threshold);
    }

    /// Encrypts both directions from now on.
    pub(crate) fn enable_encryption(&mut self, keys: &loam_net::StreamKeys) {
        self.conn.enable_encryption(keys);
    }

    /// Moves to the next state.
    pub(crate) fn into_state<T>(self) -> Io<T> {
        Io::new(self.conn)
    }

    /// Ends the write side and waits a moment for the client to close, so that
    /// what was sent last, such as a disconnect reason, is not lost to a reset.
    pub(crate) async fn shutdown(&mut self) {
        self.conn.shutdown_and_drain().await;
    }

    /// Closes the connection.
    pub(crate) async fn close(self) {
        self.conn.close().await;
    }
}

/// Decodes the packet of one frame.
fn parse<T>(frame: &[u8], decode: fn(i32, &[u8]) -> DecodeResult<T>) -> Result<T, EdgeError> {
    let mut body = frame;
    let id = read_varint(&mut body)?;
    Ok(decode(id, body)?)
}
