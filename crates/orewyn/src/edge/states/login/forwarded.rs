//! Forwarded mode: asks the Velocity proxy who the player is, and refuses a
//! login without a signed answer.

use crate::protocol::generated::login::Serverbound;
use crate::protocol::generated::login::clientbound::CustomQuery;
use crate::protocol::{Identifier, RestBytes, VarInt, marker};

use super::{disconnect, valid_name};
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::forwarding::{self, Forwarded, ForwardingSecret};
use crate::edge::io::Io;
use crate::edge::text::plain;

/// The one login request of this instance; the answer repeats the number.
const TRANSACTION: VarInt = VarInt(0);
/// What the player reads. It says nothing about which check failed.
const REFUSED: &str = "This server accepts players only through its proxy";

/// Sends the request on the forwarding channel and checks the answer.
pub(super) async fn run(
    io: &mut Io<marker::Login>,
    secret: &ForwardingSecret,
    ctx: &EdgeContext,
) -> Result<Forwarded, EdgeError> {
    io.send(&CustomQuery {
        transaction_id: TRANSACTION,
        channel: Identifier::new(forwarding::CHANNEL)?,
        payload: RestBytes::new(forwarding::request())
            .map_err(|_| EdgeError::Unexpected("forwarding request over the limit"))?,
    })
    .await?;
    let timeout = ctx.settings.handshake_timeout;
    let packet = io
        .recv(timeout, "the forwarding answer", Serverbound::decode)
        .await?;
    let Serverbound::CustomQueryAnswer(answer) = packet else {
        return Err(EdgeError::Unexpected(
            "login packet before the forwarding answer",
        ));
    };
    // A client that connects directly answers "not understood": no payload.
    let payload = answer
        .payload
        .filter(|_| answer.transaction_id == TRANSACTION);
    let why = match payload.map(|p| forwarding::read(secret, &p)) {
        Some(Ok(player)) if valid_name(&player.profile.name) => return Ok(player),
        Some(Ok(_)) => "invalid characters in the forwarded name".to_owned(),
        Some(Err(e)) => e.to_string(),
        None => "no forwarding data".to_owned(),
    };
    // Anyone who reaches the port can cause this, with no login budget.
    if ctx.shared.unforwarded.tell() {
        tracing::warn!(exception.message = %why, "forwarded login refused");
    }
    Err(disconnect(io, plain(REFUSED)).await)
}
