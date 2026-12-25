//! The client side of the Java login, towards an external instance.

use serde_json::Value;
use tokio::net::TcpStream;

use super::{Target, bungee};
use crate::edge::forwarding::{self, Forwarded, ForwardingSecret};
use crate::edge::io::{frame_limit, payload_into};
use crate::edge::states::client_info;
use crate::edge::text::plain;
use crate::model::{ClientInfo, Text};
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
    BoundedString, BoundsError, DecodeError, Identifier, Packet, RestBytes, Uuid, read_varint,
    write_str,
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
    #[error(
        "it did not ask who the player is: turn on Velocity forwarding there, or set `forwarding = \"none\"`"
    )]
    NotForwarded,
    #[error("it refused the login: {0}")]
    Refused(Value),
    #[error(transparent)]
    Answer(#[from] BoundsError),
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
    /// Ends the login: both sides are in configuration from now on. The
    /// instance learns that the proxy takes the moves of its plugins.
    pub(super) async fn acknowledge(mut self) -> Result<Connection, NetError> {
        send(&mut self.conn, &LoginAcknowledged).await?;
        if let Some(threshold) = self.compression {
            self.conn.enable_compression(threshold);
        }
        self.conn.set_frame_limit(frame_limit::PLAY);
        if let Some(register) = bungee::register() {
            send(&mut self.conn, &register).await?;
        }
        Ok(self.conn)
    }
}

/// Connects to `to` and logs in as `player`, with the version and the
/// address that the player's own handshake named.
pub(super) async fn run(
    to: &Target,
    hello: &Intention,
    player: &Forwarded,
) -> Result<Joined, Failure> {
    let stream = TcpStream::connect(&to.address).await?;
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
            name: BoundedString::truncated(&player.profile.name),
            profile_id: player.profile.id,
        },
    )
    .await?;
    let mut compression = None;
    let mut forwarded = false;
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
                // Without the question the instance made up an identity of its own.
                if to.forwarding.is_some() && !forwarded {
                    return Err(Failure::NotForwarded);
                }
                let compression = compression.filter(|_| f.options & OPTION_COMPRESSION != 0);
                return Ok(Joined {
                    profile: f.profile,
                    session_id: f.session_id,
                    pending: Pending { conn, compression },
                });
            }
            Clientbound::LoginDisconnect(d) => return Err(Failure::Refused(d.reason.value())),
            // The proxy has no cookies for another server.
            Clientbound::CookieRequest(c) => {
                let answer = CookieResponse {
                    key: c.key,
                    payload: None,
                };
                send(&mut conn, &answer).await?;
            }
            Clientbound::CustomQuery(q) => {
                let asked = q.channel.to_string() == forwarding::CHANNEL;
                let payload = match &to.forwarding {
                    Some(secret) if asked => {
                        forwarded = true;
                        Some(signed(secret, player, &q.payload)?)
                    }
                    // Any other question is one that the proxy does not know.
                    _ => None,
                };
                let answer = CustomQueryAnswer {
                    transaction_id: q.transaction_id,
                    payload,
                };
                send(&mut conn, &answer).await?;
            }
        }
    }
}

/// The answer to the forwarding question with data `requested`.
fn signed(
    secret: &ForwardingSecret,
    player: &Forwarded,
    requested: &[u8],
) -> Result<RestBytes<1_048_576>, BoundsError> {
    RestBytes::new(forwarding::write(secret, player, requested))
}

async fn send<P: Packet<DirectionMarker = Serverbound>>(
    conn: &mut Connection,
    packet: &P,
) -> Result<(), NetError> {
    let mut payload = Vec::with_capacity(64);
    payload_into(&mut payload, packet);
    conn.write_frame(&payload).await
}
