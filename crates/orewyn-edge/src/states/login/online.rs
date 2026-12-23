//! Online mode: the X25519 key exchange, the session check, and encryption.

use orewyn_net::auth::exchange::{Common, KeyPair, PeerInfo, SERVER_NAME, Side, random_salt};
use orewyn_net::auth::session::{Profile, SessionService};
use orewyn_net::{StreamKey, StreamKeys};
use orewyn_protocol::generated::login::Serverbound;
use orewyn_protocol::generated::login::clientbound::{ApplyOptions, Key};
use orewyn_protocol::{BoundedString, PROTOCOL_VERSION, PrefixedBytes, marker};

use super::disconnect;
use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::text::translate;

/// Flag of `apply_options`: turn on encryption.
const OPTION_ENCRYPTION: i8 = 1;

/// Checks the player and turns on encryption. Returns the verified profile.
pub(super) async fn run(
    io: &mut Io<marker::Login>,
    name: String,
    service: &SessionService,
    ctx: &EdgeContext,
) -> Result<Profile, EdgeError> {
    let timeout = ctx.settings.handshake_timeout;
    let pair = KeyPair::generate()?;
    let common = Common {
        protocol: PROTOCOL_VERSION,
        salt: random_salt()?,
        authenticate: true,
    };
    io.send(&Key {
        salt: common.salt,
        server_id: BoundedString::truncated(SERVER_NAME),
        server_key: PrefixedBytes::new(pair.public_spki())
            .map_err(|_| EdgeError::Unexpected("public key over the limit"))?,
        should_authenticate: true,
    })
    .await?;
    let Serverbound::Key(answer) = io.recv(timeout, "the key", Serverbound::decode).await? else {
        return Err(EdgeError::Unexpected("login packet before the key"));
    };
    let client = PeerInfo {
        name: name.clone(),
        key: answer.client_key.into_vec(),
    };
    let session = pair.agree(Side::Server, SERVER_NAME, &client, common)?;
    session.verify_integrity(&answer.signature)?;

    let profile = match service.has_joined(&name, &session.server_id()).await {
        Ok(Some(profile)) => profile,
        Ok(None) => {
            let reason = translate("multiplayer.disconnect.unverified_username", &[]);
            return Err(disconnect(io, reason).await);
        }
        Err(e) => {
            tracing::warn!("session check failed: {e}");
            let reason = translate("multiplayer.disconnect.authservers_down", &[]);
            return Err(disconnect(io, reason).await);
        }
    };

    io.send(&ApplyOptions {
        options: OPTION_ENCRYPTION,
    })
    .await?;
    let Serverbound::OptionsApplied(_) = io
        .recv(timeout, "options_applied", Serverbound::decode)
        .await?
    else {
        return Err(EdgeError::Unexpected("login packet before options_applied"));
    };
    let (outbound, inbound) = session.stream_keys(Side::Server);
    io.enable_encryption(&StreamKeys {
        outbound: StreamKey {
            key: outbound.key,
            iv: outbound.iv,
        },
        inbound: StreamKey {
            key: inbound.key,
            iv: inbound.iv,
        },
    });
    Ok(profile)
}
