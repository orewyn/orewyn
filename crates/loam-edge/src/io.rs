//! A connection tagged with its protocol state.

use std::marker::PhantomData;
use std::time::Duration;

use loam_net::Connection;
use loam_protocol::marker::Clientbound;
use loam_protocol::{DecodeResult, Packet, read_varint, write_varint};

use crate::error::EdgeError;

/// A clientbound packet of state `S`, encoded and compressed once for every
/// client that gets the same bytes.
pub(crate) struct Framed<S> {
    frame: Vec<u8>,
    state: PhantomData<S>,
}

impl<S> Framed<S> {
    /// Frames `packet` for connections that compress from `threshold` bytes on.
    pub(crate) fn new<P>(packet: &P, threshold: Option<usize>) -> Self
    where
        P: Packet<StateMarker = S, DirectionMarker = Clientbound>,
    {
        Self {
            frame: loam_net::frame::encode(&payload(packet), threshold),
            state: PhantomData,
        }
    }
}

impl<S> std::fmt::Debug for Framed<S> {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Framed({} bytes)", self.frame.len())
    }
}

/// The packet ID and the body of `packet`.
fn payload<P: Packet>(packet: &P) -> Vec<u8> {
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

/// The longest frame a client may send in each state
/// ([ADR 0152](../../../docs/adr/0152-security-standards-and-their-guard-rails.md)).
/// A frame's length is the client's claim, and the connection makes room
/// for it, so a state whose packets are short accepts only short frames.
pub(crate) mod frame_limit {
    /// Handshake, status and login: the longest packet that the edge reads
    /// is a stored cookie of 5,120 bytes.
    pub(crate) const BEFORE_CONFIGURATION: usize = 8 * 1024;
    /// Configuration: the longest is a custom payload of 32,767 bytes.
    pub(crate) const CONFIGURATION: usize = 64 * 1024;
    /// Play: the limit of the protocol.
    pub(crate) const PLAY: usize = loam_net::MAX_FRAME;
}

impl Io<loam_protocol::marker::Handshake> {
    /// Wraps a connection that was just accepted.
    pub(crate) fn accepted(mut conn: Connection) -> Self {
        conn.set_frame_limit(frame_limit::BEFORE_CONFIGURATION);
        Self::new(conn)
    }
}

impl<S> Io<S> {
    const fn new(conn: Connection) -> Self {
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
        self.conn.write_frame(&payload(packet)).await?;
        Ok(())
    }

    /// Sends packets that were framed once, in one write. They must be framed
    /// with the compression threshold of this connection.
    pub(crate) async fn send_framed<'a>(
        &mut self,
        packets: impl IntoIterator<Item = &'a Framed<S>>,
    ) -> Result<(), EdgeError>
    where
        S: 'a,
    {
        for packet in packets {
            self.conn.queue_encoded(&packet.frame);
        }
        self.conn.flush().await?;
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

    /// Moves to the next state, whose frames may have up to `frame_limit` bytes.
    pub(crate) fn into_state<T>(mut self, frame_limit: usize) -> Io<T> {
        self.conn.set_frame_limit(frame_limit);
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
