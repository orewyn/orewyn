//! Players of a proxy on an external instance: a Paper or vanilla server that
//! speaks the Java protocol. The proxy logs in there as the player's client
//! would, gives the client the profile that the instance answers with, and
//! then carries the packets both ways
//! ([ADR i0271](../../../../../../docs/adr/i0271-external-instances.md)).

mod login;
mod relay;

use std::sync::Arc;

pub(crate) use relay::relay;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::forwarding::{Forwarded, ForwardingSecret};
use crate::edge::io::{Io, frame_limit};
use crate::edge::states::login::slot::LoginSlot;
use crate::edge::states::login::{disconnect, finish};
use crate::edge::text::plain;
use crate::net::Connection;
use crate::protocol::Uuid;
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::marker;

/// How to reach an external instance.
#[derive(Debug, Clone)]
pub(crate) struct Target {
    /// Its `host:port`.
    pub(crate) address: String,
    /// The secret to sign who a player is with; `None` if it takes no forwarding.
    pub(crate) forwarding: Option<ForwardingSecret>,
}

/// The external instance that a player goes to.
pub(crate) struct External {
    /// Its name in `cluster.external`.
    pub(crate) name: String,
    /// How to reach it.
    pub(crate) target: Target,
}

/// A player who is logged in on both sides.
pub(crate) struct Relayed {
    client: Connection,
    instance: Connection,
    /// The player's ID on the proxy, which the instance may not share.
    player: Uuid,
    /// The player's place on the proxy, until the connection ends.
    _place: Option<LoginSlot>,
}

/// Logs the player in on `to` and ends the login of the client with the
/// instance's answer. A player whom the instance does not take is told why.
pub(crate) async fn join(
    mut io: Io<marker::Login>,
    ctx: &Arc<EdgeContext>,
    hello: &Intention,
    player: &Forwarded,
    to: External,
    place: Option<LoginSlot>,
) -> Result<Relayed, EdgeError> {
    let timeout = ctx.settings.handshake_timeout;
    let logged_in = tokio::time::timeout(timeout, login::run(&to.target, hello, player)).await;
    let joined = match logged_in {
        Ok(Ok(joined)) => joined,
        Ok(Err(e)) => {
            tracing::warn!(name = %player.profile.name, instance = %to.name, "cannot join: {e}");
            let reason = e.shown(&to.name);
            return Err(disconnect(&mut io, reason).await);
        }
        Err(_) => {
            tracing::warn!(name = %player.profile.name, instance = %to.name, "cannot join: no answer in {timeout:?}");
            let reason = plain(&format!("The instance {} does not answer.", to.name));
            return Err(disconnect(&mut io, reason).await);
        }
    };
    let client = finish(io, joined.profile, joined.session_id, ctx).await?;
    // The instance starts its configuration only now, when the client can take it.
    let instance = joined.pending.acknowledge().await?;
    tracing::info!(name = %player.profile.name, instance = %to.name, "joined an external instance");
    Ok(Relayed {
        client: client.into_connection(frame_limit::PLAY),
        instance,
        player: player.profile.id,
        _place: place,
    })
}
