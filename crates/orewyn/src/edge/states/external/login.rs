//! The client side of the Java login, towards an external instance.

use serde_json::Value;
use tokio::net::TcpStream;

use crate::edge::io::{frame_limit, payload_into};
use crate::edge::states::client_info;
use crate::edge::text::plain;
use crate::model::{ClientInfo, Text};
use crate::net::auth::session::Profile;
use crate::net::{Connection, ConnectionConfig, NetError};
use crate::protocol::generated::configuration::serverbound::{ClientInformation, CustomPayload};
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::generated::login::Clientbound;
use crate::protocol::generated::login::serverbound::{
    CookieResponse, CustomQueryAnswer, Hello, LoginAcknowledged, OptionsApplied,
};
use crate::protocol::generated::types::{GameProfile, Intent};
use crate::protocol::marker::Serverbound;
use crate::protocol::{
    BoundedString, DecodeError, Identifier, Packet, RestBytes, Uuid, read_varint, write_str,
};

/// Flag of `apply_options`: turn on encryption.
const OPTION_ENCRYPTION: i8 = 1;
/// Flag of `login_finished`: turn on compression.
const OPTION_COMPRESSION: i8 = 2;

/// Why an external instance did not take a player.
#[derive(Debug, thiserror::Error)]
pub(super) enum Failure {
    #[error("cannot connect: {0}")]
    Connect(#[from] std::io::Error),
    #[error(transparent)]
    Net(#[from] NetError),
    #[error("bad packet: {0}")]
    Decode(#[from] DecodeError),
    #[error("it has online-mode on: set online-mode=false, the proxy checks the players")]
    Online,
    #[error("it refused the login: {0}")]
    Refused(Value),
}

impl Failure {
    /// What the player reads. An instance's own reason is passed on as it is.
    pub(super) fn shown(&self, name: &str) -> Value {
        match self {
            Self::Refused(reason) => reason.clone(),
            _ => plain(&format!("Cannot join the instance {name}.")),
        }
    }
}

impl Failure {
    /// What a player who is in play reads: the plain or translated reason of
    /// the instance.
    pub(super) fn told(&self, name: &str) -> Text {
        let shown = self.shown(name);
        let part = |key| shown.get(key).and_then(Value::as_str);
        part("translate")
            .map(Text::translated)
            .or_else(|| part("text").or_else(|| shown.as_str()).map(Text::plain))
            .unwrap_or_else(|| Text::plain(format!("Cannot join the instance {name}.")))
    }
}

/// Sends what a client says about itself at its first join: its brand, its
/// plugin channels and its settings.
pub(super) async fn introduce(conn: &mut Connection, client: &ClientInfo) -> Result<(), NetError> {
    let mut brand = Vec::new();
    if !client.brand.is_empty() {
        write_str(&mut brand, &client.brand);
    }
    let channels = client.channels.join("\0").into_bytes();
    for (channel, data) in [("brand", brand), ("register", channels)] {
        if let (false, Ok(channel), Ok(data)) = (
            data.is_empty(),
            Identifier::minecraft(channel),
            RestBytes::new(data),
        ) {
            send(conn, &CustomPayload { channel, data }).await?;
        }
    }
    match client_info::wire(client) {
        Some(information) => send(conn, &ClientInformation { information }).await,
        None => Ok(()),
    }
}

/// An external instance that took the player.
pub(super) struct Joined {
    pub(super) profile: GameProfile,
    pub(super) session_id: Uuid,
    pub(super) pending: Pending,
}

/// The connection to an instance whose `login_finished` waits for the answer.
pub(super) struct Pending {
    conn: Connection,
    compression: Option<usize>,
}

impl Pending {
    /// Ends the login: both sides are in configuration from now on.
    pub(super) async fn acknowledge(mut self) -> Result<Connection, NetError> {
        send(&mut self.conn, &LoginAcknowledged).await?;
        if let Some(threshold) = self.compression {
            self.conn.enable_compression(threshold);
        }
        self.conn.set_frame_limit(frame_limit::PLAY);
        Ok(self.conn)
    }
}

/// Connects to `address` and logs in as `player`, with the version and the
/// address that the player's own handshake named.
pub(super) async fn run(
    address: &str,
    hello: &Intention,
    player: &Profile,
) -> Result<Joined, Failure> {
    let stream = TcpStream::connect(address).await?;
    let peer = stream.peer_addr()?;
    let mut conn = Connection::new(stream, peer, ConnectionConfig::default());
    conn.set_frame_limit(frame_limit::CONFIGURATION);
    send(
        &mut conn,
        &Intention {
            protocol_version: hello.protocol_version,
            host_name: hello.host_name.clone(),
            port: hello.port,
            intention: Intent::Login,
        },
    )
    .await?;
    send(
        &mut conn,
        &Hello {
            name: BoundedString::truncated(&player.name),
            profile_id: player.id,
        },
    )
    .await?;
    let mut compression = None;
    loop {
        let frame = conn.read_frame().await?;
        let mut body = frame.as_slice();
        let id = read_varint(&mut body)?;
        match Clientbound::decode(id, body)? {
            Clientbound::Key(_) => return Err(Failure::Online),
            Clientbound::ApplyOptions(o) if o.options & OPTION_ENCRYPTION != 0 => {
                return Err(Failure::Online);
            }
            Clientbound::ApplyOptions(_) => send(&mut conn, &OptionsApplied).await?,
            // A negative threshold means no compression.
            Clientbound::SetupCompression(c) => compression = usize::try_from(c.threshold.0).ok(),
            Clientbound::LoginFinished(f) => {
                let compression = compression.filter(|_| f.options & OPTION_COMPRESSION != 0);
                return Ok(Joined {
                    profile: f.profile,
                    session_id: f.session_id,
                    pending: Pending { conn, compression },
                });
            }
            Clientbound::LoginDisconnect(d) => return Err(Failure::Refused(d.reason.value())),
            // The proxy has no cookies for another server and no plugin channels.
            Clientbound::CookieRequest(c) => {
                let answer = CookieResponse {
                    key: c.key,
                    payload: None,
                };
                send(&mut conn, &answer).await?;
            }
            Clientbound::CustomQuery(q) => {
                let answer = CustomQueryAnswer {
                    transaction_id: q.transaction_id,
                    payload: None,
                };
                send(&mut conn, &answer).await?;
            }
        }
    }
}

async fn send<P: Packet<DirectionMarker = Serverbound>>(
    conn: &mut Connection,
    packet: &P,
) -> Result<(), NetError> {
    let mut payload = Vec::with_capacity(64);
    payload_into(&mut payload, packet);
    conn.write_frame(&payload).await
}
