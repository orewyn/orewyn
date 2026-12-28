//! A connection tagged with its protocol state.

use std::marker::PhantomData;
use std::time::Duration;

use crate::net::Connection;
use crate::protocol::marker::Clientbound;
use crate::protocol::{DecodeResult, Packet, read_varint, write_varint};

use crate::edge::error::EdgeError;

/// The most capacity the packet buffer keeps: one large packet must not stay allocated for the
/// life of the connection.
const KEEP_PAYLOAD: usize = 64 * 1024;

/// Writes a packet's ID and body to `out`.
pub(crate) fn payload_into<P: Packet>(out: &mut Vec<u8>, packet: &P) {
    write_varint(out, P::ID);
    packet.encode(out);
}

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
            frame: crate::net::frame::encode(&payload(packet), threshold),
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
pub(crate) fn payload<P: Packet>(packet: &P) -> Vec<u8> {
    let mut payload = Vec::with_capacity(64);
    payload_into(&mut payload, packet);
    payload
}

/// A connection in state `S`. [`Io::send`] only takes clientbound packets
/// of state `S`, so the compiler rejects a packet sent in the wrong state.
pub struct Io<S> {
    conn: Connection,
    /// The packet being encoded, kept so that sending allocates nothing.
    payload: Vec<u8>,
    /// The bytes of the last packet read with [`Io::next`] or [`Io::buffered`].
    read: usize,
    state: PhantomData<S>,
}

/// The longest frame a client may send in each state
/// ([ADR-0116](../../../docs/adr/ADR-0116-security-standards-and-their-guard-rails.md)).
/// A frame's length is the client's claim, and the connection makes room
/// for it, so a state whose packets are short accepts only short frames.
pub(crate) mod frame_limit {
    /// Handshake, status and login: the longest packet that the edge reads
    /// is a stored cookie of 5,120 bytes.
    pub(crate) const BEFORE_CONFIGURATION: usize = 8 * 1024;
    /// Configuration: the longest is a custom payload of 32,767 bytes.
    pub(crate) const CONFIGURATION: usize = 64 * 1024;
    /// Play: the limit of the protocol.
    pub(crate) const PLAY: usize = crate::net::MAX_FRAME;
}

impl Io<crate::protocol::marker::Handshake> {
    /// Wraps a connection that was just accepted.
    pub(crate) fn accepted(mut conn: Connection) -> Self {
        conn.set_frame_limit(frame_limit::BEFORE_CONFIGURATION);
        Self::new(conn)
    }
}

impl Io<crate::protocol::marker::Play> {
    /// Takes back a connection that was carried and whose client is in play.
    pub(crate) fn carried(conn: Connection) -> Self {
        Self::new(conn)
    }
}

impl<S> Io<S> {
    const fn new(conn: Connection) -> Self {
        Self {
            conn,
            payload: Vec::new(),
            read: 0,
            state: PhantomData,
        }
    }

    /// Sends one packet of this state.
    pub(crate) async fn send<P>(&mut self, packet: &P) -> Result<(), EdgeError>
    where
        P: Packet<StateMarker = S, DirectionMarker = Clientbound>,
    {
        self.queue(packet);
        self.flush().await
    }

    /// Frames a packet of this state for the next [`Io::flush`], so that several packets
    /// leave in one write.
    pub(crate) fn queue<P>(&mut self, packet: &P)
    where
        P: Packet<StateMarker = S, DirectionMarker = Clientbound>,
    {
        self.payload.clear();
        payload_into(&mut self.payload, packet);
        self.conn.queue_frame(&self.payload);
        if self.payload.capacity() > KEEP_PAYLOAD {
            self.payload = Vec::new();
        }
    }

    /// Queues a frame that was built for many clients, with this connection's compression.
    pub(crate) fn queue_frame(&mut self, frame: &[u8]) {
        self.conn.queue_encoded(frame);
    }

    /// Writes the queued packets.
    pub(crate) async fn flush(&mut self) -> Result<(), EdgeError> {
        self.conn.flush().await?;
        Ok(())
    }

    /// Sends packets that were framed once, in one write. They must be framed
    /// with the compression threshold of this connection.
    pub(crate) async fn send_framed(&mut self, packets: &[Framed<S>]) -> Result<(), EdgeError> {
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
        let frame = self.conn.read_frame().await?;
        self.read = frame.len();
        parse(&frame, decode)
    }

    /// The bytes of the last packet of play, with its ID.
    pub(crate) const fn read_bytes(&self) -> usize {
        self.read
    }

    /// The next packet if it has arrived already.
    pub(crate) fn buffered<T>(
        &mut self,
        decode: fn(i32, &[u8]) -> DecodeResult<T>,
    ) -> Result<Option<T>, EdgeError> {
        match self.conn.buffered_frame()? {
            Some(frame) => {
                self.read = frame.len();
                parse(&frame, decode).map(Some)
            }
            None => Ok(None),
        }
    }

    /// Compresses packets of at least `threshold` bytes from now on.
    pub(crate) fn enable_compression(&mut self, threshold: usize) {
        self.conn.enable_compression(threshold);
    }

    /// Encrypts both directions from now on.
    pub(crate) fn enable_encryption(&mut self, keys: &crate::net::StreamKeys) {
        self.conn.enable_encryption(keys);
    }

    /// Gives up the states, for a connection whose packets are only carried on.
    pub(crate) fn into_connection(mut self, frame_limit: usize) -> Connection {
        self.conn.set_frame_limit(frame_limit);
        self.conn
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
