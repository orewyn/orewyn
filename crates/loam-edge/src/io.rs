//! A connection tagged with its protocol state.

use std::marker::PhantomData;
use std::time::Duration;

use loam_net::Connection;
use loam_protocol::marker::Clientbound;
use loam_protocol::{DecodeResult, Packet, read_varint, write_varint};

use crate::error::EdgeError;

/// The payload of a packet: its ID, then its body.
pub(crate) fn encode<P: Packet>(packet: &P) -> Vec<u8> {
    let mut payload = Vec::with_capacity(64);
    write_varint(&mut payload, P::ID);
    packet.encode(&mut payload);
    payload
}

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
        self.send_encoded(&encode(packet)).await
    }

    /// Sends a payload that [`encode`] made of a packet of this state.
    pub(crate) async fn send_encoded(&mut self, payload: &[u8]) -> Result<(), EdgeError> {
        self.conn.write_frame(payload).await?;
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
        let mut body = frame.as_slice();
        let id = read_varint(&mut body)?;
        Ok(decode(id, body)?)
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

    /// Ends the write side; the client sees the end after what was sent.
    pub(crate) async fn shutdown(&mut self) {
        self.conn.shutdown().await;
    }

    /// Closes the connection.
    pub(crate) async fn close(self) {
        self.conn.close().await;
    }
}
