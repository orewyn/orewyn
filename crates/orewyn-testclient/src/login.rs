//! The client side of login, offline and online.

use crate::net::auth::exchange::{Common, DirectionKey, KeyPair, PeerInfo, Side};
use crate::net::{StreamKey, StreamKeys};
use crate::protocol::generated::login::Clientbound;
use crate::protocol::generated::login::clientbound::Key as ServerKey;
use crate::protocol::generated::login::serverbound::{
    CookieResponse, CustomQueryAnswer, Hello, Key, LoginAcknowledged, OptionsApplied,
};
use crate::protocol::generated::types::{GameProfile, Intent};
use crate::protocol::{BoundedString, PROTOCOL_VERSION, PrefixedBytes, RestBytes};
use serde_json::Value;

use crate::tools::testclient::client::TestClient;
use crate::tools::testclient::error::ClientError;

/// How a login ended.
#[derive(Debug, Clone, PartialEq)]
pub enum LoginOutcome {
    /// `login_finished` arrived and the client acknowledged it.
    Finished(GameProfile),
    /// The instance sent `login_disconnect` with this reason.
    Disconnected(Value),
}

impl TestClient {
    /// Sends the login handshake and logs in as `name`. If the instance
    /// asks for authentication, `join` gets the name and `serverId`, as
    /// the vanilla client would send them to the session service.
    ///
    /// # Errors
    ///
    /// Fails on a timeout, a closed connection or a bad packet.
    pub async fn login(
        &mut self,
        name: &str,
        join: impl FnMut(&str, &str),
    ) -> Result<LoginOutcome, ClientError> {
        self.handshake(Intent::Login).await?;
        self.login_after_handshake(name, join).await
    }

    /// Logs in as `name` after a handshake sent by the test.
    ///
    /// # Errors
    ///
    /// Fails on a timeout, a closed connection or a bad packet.
    pub async fn login_after_handshake(
        &mut self,
        name: &str,
        mut join: impl FnMut(&str, &str),
    ) -> Result<LoginOutcome, ClientError> {
        self.send_packet(&Hello {
            name: BoundedString::truncated(name),
            profile_id: crate::net::auth::offline_uuid(name),
        })
        .await?;
        let mut keys = None;
        let mut threshold = None;
        loop {
            match self
                .recv_packet("a login packet", Clientbound::decode)
                .await?
            {
                Clientbound::Key(k) => keys = Some(self.answer_key(name, &k, &mut join).await?),
                Clientbound::ApplyOptions(o) => {
                    // Like vanilla: answer in the clear, then encrypt.
                    self.send_packet(&OptionsApplied).await?;
                    if o.options & 1 != 0 {
                        let (out, inb) = keys.take().ok_or_else(|| unexpected("no key"))?;
                        self.conn.enable_encryption(&StreamKeys {
                            outbound: StreamKey {
                                key: out.key,
                                iv: out.iv,
                            },
                            inbound: StreamKey {
                                key: inb.key,
                                iv: inb.iv,
                            },
                        });
                    }
                }
                Clientbound::SetupCompression(c) => threshold = Some(c.threshold.0),
                Clientbound::LoginFinished(f) => {
                    self.send_packet(&LoginAcknowledged).await?;
                    self.state = crate::protocol::State::Configuration;
                    if f.options & 2 != 0 {
                        let t = threshold.ok_or_else(|| unexpected("no threshold"))?;
                        self.conn
                            .enable_compression(usize::try_from(t).map_err(unexpected)?);
                    }
                    self.profile_id = Some(f.profile.id);
                    return Ok(LoginOutcome::Finished(f.profile));
                }
                Clientbound::LoginDisconnect(d) => {
                    return Ok(LoginOutcome::Disconnected(d.reason.value()));
                }
                Clientbound::CookieRequest(c) => {
                    let payload = self
                        .cookies
                        .get(&c.key.to_string())
                        .map(|data| PrefixedBytes::new(data.clone()))
                        .transpose()
                        .map_err(unexpected)?;
                    self.send_packet(&CookieResponse {
                        key: c.key,
                        payload,
                    })
                    .await?;
                }
                Clientbound::CustomQuery(q) => {
                    let payload = match &mut self.query_answer {
                        Some(answer) => answer(q.channel.as_str(), &q.payload),
                        None => None,
                    };
                    self.send_packet(&CustomQueryAnswer {
                        transaction_id: q.transaction_id,
                        payload: payload
                            .map(RestBytes::new)
                            .transpose()
                            .map_err(unexpected)?,
                    })
                    .await?;
                }
            }
        }
    }
}

impl TestClient {
    /// Runs the client side of the key exchange and sends the key packet.
    async fn answer_key(
        &mut self,
        name: &str,
        k: &ServerKey,
        join: &mut impl FnMut(&str, &str),
    ) -> Result<(DirectionKey, DirectionKey), ClientError> {
        let pair = KeyPair::generate().map_err(unexpected)?;
        let own_key = pair.public_spki();
        let server = PeerInfo {
            name: k.server_id.as_str().to_owned(),
            key: k.server_key.to_vec(),
        };
        let common = Common {
            protocol: PROTOCOL_VERSION,
            salt: k.salt,
            authenticate: k.should_authenticate,
        };
        let s = pair
            .agree(Side::Client, name, &server, common)
            .map_err(unexpected)?;
        if k.should_authenticate {
            join(name, &s.server_id());
        }
        self.send_packet(&Key {
            client_key: PrefixedBytes::new(own_key).map_err(unexpected)?,
            signature: s.integrity_digest(),
        })
        .await?;
        Ok(s.stream_keys(Side::Client))
    }
}

fn unexpected(e: impl std::fmt::Display) -> ClientError {
    ClientError::Unexpected(e.to_string())
}
