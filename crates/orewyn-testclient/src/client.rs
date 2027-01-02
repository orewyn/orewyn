//! The connection and raw packet access.

use std::net::SocketAddr;
use std::time::Duration;

use crate::net::{Connection, ConnectionConfig};
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::generated::play::clientbound::InitializeBorder;
use crate::protocol::generated::types::Intent;
use crate::protocol::marker::Serverbound;
use crate::protocol::{
    BoundedString, DecodeResult, PROTOCOL_VERSION, Packet, State, VarInt, read_varint, write_varint,
};
use tokio::io::AsyncWriteExt as _;
use tokio::net::TcpStream;

use crate::tools::testclient::capture::Captured;
use crate::tools::testclient::commands::Sky;
use crate::tools::testclient::commands::TimeTold;
use crate::tools::testclient::error::ClientError;

/// How long the client waits for each packet.
const RECV_TIMEOUT: Duration = Duration::from_secs(10);

/// Answers a login plugin request from its channel and data; `None` for "not
/// understood", as the vanilla client says to every channel.
pub type QueryAnswer = Box<dyn FnMut(&str, &[u8]) -> Option<Vec<u8>> + Send>;

/// A client connection to an instance.
pub struct TestClient {
    pub(crate) conn: Connection,
    addr: SocketAddr,
    /// The state the client is in, for recording.
    pub(crate) state: State,
    /// The player's profile ID, once login finished.
    pub(crate) profile_id: Option<crate::protocol::Uuid>,
    /// The received frames, when recording.
    recording: Option<Vec<Captured>>,
    pub(crate) view: crate::tools::testclient::chunks::View,
    /// Where each entity that the client shows is, for its relative moves.
    pub(crate) placed: crate::tools::testclient::placed::Placed,
    /// The entities that the client shows. Boxed, so that the future of a test stays small.
    pub(crate) entities: Box<crate::tools::testclient::entities::Entities>,
    /// The container ID of the last menu opened.
    pub(crate) menu: i32,
    /// The inline dialog last shown.
    pub(crate) dialog: Option<crate::protocol::Nbt>,
    /// The custom click of the message last received that has one.
    pub(crate) message_click:
        Option<crate::protocol::generated::play::serverbound::CustomClickAction>,
    /// The book and the sign editor last shown.
    pub(crate) written: crate::tools::testclient::written::Written,
    /// The list of the villager's screen last shown.
    pub(crate) merchant: Option<crate::protocol::generated::play::clientbound::MerchantOffers>,
    /// Chunks per tick that the client asks for after each chunk batch.
    pub(crate) chunk_rate: f32,
    /// Where the last join or respawn said that the player last died: dimension and block.
    pub last_death: Option<(String, [i32; 3])>,
    /// The entity ID that the instance gave this player.
    pub(crate) entity_id: Option<i32>,
    /// The operator level that the instance last told this player.
    pub(crate) operator_level: Option<u8>,
    /// The lines of the last command tree.
    pub(crate) tree: Vec<String>,
    pub(crate) restricted: Vec<String>,
    /// The last `(game time, day time)`.
    pub(crate) time: TimeTold,
    /// Whether recipe book packets are seen. Every join sends them, so other tests turn this off.
    pub recipe_book: bool,
    /// The last world border.
    pub(crate) border: Option<InitializeBorder>,
    /// The weather as the instance told it.
    pub(crate) sky: Sky,
    /// The last `(tick rate, frozen)`, and the ticks of the last step.
    pub(crate) ticking: (Option<(f32, bool)>, Option<i32>),
    /// Whether every received frame is checked to encode again unchanged.
    verify: bool,
    /// What the client says about itself in configuration.
    pub hello: crate::tools::testclient::configuration::Hello,
    /// The signed chat, boxed.
    pub(crate) chat: Box<crate::tools::testclient::signed::ChatState>,
    /// Answers login plugin requests, as a proxy does; without it, none.
    pub query_answer: Option<QueryAnswer>,
    /// The cookies the client has, by name; a login request gets them.
    pub cookies: std::collections::BTreeMap<String, Vec<u8>>,
}

impl TestClient {
    /// Connects to `addr`.
    ///
    /// # Errors
    ///
    /// Fails if the connection cannot be opened.
    pub async fn connect(addr: SocketAddr) -> Result<Self, ClientError> {
        Self::connect_through(addr, &[]).await
    }

    /// Connects to `addr` and sends `header` first, as a load balancer sends a
    /// PROXY protocol header.
    ///
    /// # Errors
    ///
    /// Fails if the connection cannot be opened or written.
    pub async fn connect_through(addr: SocketAddr, header: &[u8]) -> Result<Self, ClientError> {
        let mut stream = TcpStream::connect(addr).await?;
        stream.write_all(header).await?;
        Ok(Self {
            conn: Connection::new(stream, addr, ConnectionConfig::default()),
            addr,
            state: State::Handshake,
            profile_id: None,
            recording: None,
            verify: false,
            chunk_rate: crate::tools::testclient::chunks::CHUNK_RATE,
            hello: crate::tools::testclient::configuration::Hello::default(),
            view: crate::tools::testclient::chunks::View::default(),
            placed: crate::tools::testclient::placed::Placed::default(),
            entities: Box::default(),
            menu: 0,
            dialog: None,
            message_click: None,
            written: crate::tools::testclient::written::Written::default(),
            merchant: None,
            entity_id: None,
            last_death: None,
            operator_level: None,
            tree: Vec::new(),
            restricted: Vec::new(),
            time: TimeTold::default(),
            border: None,
            sky: Sky::default(),
            ticking: (None, None),
            recipe_book: true,
            chat: Box::default(),
            query_answer: None,
            cookies: std::collections::BTreeMap::new(),
        })
    }

    /// Checks every frame received from now on: it must decode and encode
    /// again to the same bytes, or the receive fails with
    /// [`ClientError::Codec`].
    pub const fn verify_codecs(&mut self) {
        self.verify = true;
    }

    /// Starts keeping every frame the client receives.
    pub fn record(&mut self) {
        self.recording.get_or_insert_with(Vec::new);
    }

    /// The frames received since [`TestClient::record`], which keeps
    /// recording.
    pub fn take_recording(&mut self) -> Vec<Captured> {
        self.recording
            .as_mut()
            .map(std::mem::take)
            .unwrap_or_default()
    }

    /// Sends the handshake with this client's protocol version.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn handshake(&mut self, intent: Intent) -> Result<(), ClientError> {
        self.handshake_as(PROTOCOL_VERSION, intent).await
    }

    /// Sends the handshake with any protocol version.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn handshake_as(&mut self, protocol: i32, intent: Intent) -> Result<(), ClientError> {
        self.state = match intent {
            Intent::Status => State::Status,
            _ => State::Login,
        };
        let host = self.addr.ip().to_string();
        self.send_packet(&Intention {
            protocol_version: VarInt(protocol),
            host_name: BoundedString::truncated(&host),
            port: self.addr.port(),
            intention: intent,
        })
        .await
    }

    /// Sends one serverbound packet.
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn send_packet<P>(&mut self, packet: &P) -> Result<(), ClientError>
    where
        P: Packet<DirectionMarker = Serverbound>,
    {
        let mut payload = Vec::new();
        write_varint(&mut payload, P::ID);
        packet.encode(&mut payload);
        self.send_raw(&payload).await
    }

    /// Sends one frame with any payload (packet ID and body).
    ///
    /// # Errors
    ///
    /// Fails if the write fails.
    pub async fn send_raw(&mut self, payload: &[u8]) -> Result<(), ClientError> {
        Ok(self.conn.write_frame(payload).await?)
    }

    /// Waits for the next packet and decodes it with `decode`, the
    /// generated `Any::decode` of the expected state.
    ///
    /// # Errors
    ///
    /// Fails on a timeout, a closed connection or a bad packet.
    pub async fn recv_packet<T>(
        &mut self,
        what: &'static str,
        decode: fn(i32, &[u8]) -> DecodeResult<T>,
    ) -> Result<T, ClientError> {
        let frame = tokio::time::timeout(RECV_TIMEOUT, self.conn.read_frame())
            .await
            .map_err(|_| ClientError::Timeout(what))??;
        if let Some(frames) = &mut self.recording {
            frames.push(Captured {
                state: self.state,
                payload: frame.clone(),
            });
        }
        if self.verify {
            crate::tools::testclient::codec::check_frame(self.state, &frame)
                .map_err(ClientError::Codec)?;
        }
        let mut body = frame.as_slice();
        let id = read_varint(&mut body)?;
        Ok(decode(id, body)?)
    }

    /// Whether the instance closed the connection, waiting up to the
    /// receive timeout.
    pub async fn is_closed(&mut self) -> bool {
        matches!(
            tokio::time::timeout(RECV_TIMEOUT, self.conn.read_frame()).await,
            Ok(Err(_))
        )
    }
}
