//! Players of a proxy on an external instance: a Paper or vanilla server that
//! speaks the Java protocol. The proxy logs in there as the player's client
//! would, gives the client the profile that the instance answers with, and
//! then carries the packets both ways
//! ([ADR-0296](../../../../../../docs/adr/ADR-0296-external-instances.md)). A
//! player can move to and from it
//! ([ADR-0298](../../../../../../docs/adr/ADR-0298-switching-to-external-instances.md)),
//! and a plugin of the instance can ask for the move.

mod bungee;
mod login;
mod relay;
mod watch;

use std::sync::Arc;
use std::time::Duration;

pub(crate) use relay::{Carried, relay};

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::forwarding::{Forwarded, ForwardingSecret};
use crate::edge::io::{Io, frame_limit};
use crate::edge::states::login::{disconnect, finish};
use crate::edge::text::plain;
use crate::model::{ClientInfo, ConnectionInfo, Text};
use crate::net::auth::session::Profile;
use crate::net::{Connection, NetError};
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::generated::types::Intent;
use crate::protocol::{BoundedString, VarInt, marker};

/// How to reach an external instance.
#[derive(Debug, Clone)]
pub struct Target {
    /// Its `host:port`.
    pub address: String,
    /// The secret to sign who a player is with; `None` if it takes no forwarding.
    pub forwarding: Option<ForwardingSecret>,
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
    /// The instance's name in `cluster.external`.
    name: String,
}

impl Relayed {
    pub(crate) fn name(&self) -> &str {
        &self.name
    }
}

/// An external instance that took a player who moves there, and whose login
/// waits for the client to leave its world.
pub(crate) struct LoggedIn {
    name: String,
    pending: login::Pending,
}

impl LoggedIn {
    /// Ends the login for a client that is in configuration, and tells the
    /// instance what the client said about itself: a client says it only when
    /// it first joins.
    pub(crate) async fn arrive(
        self,
        io: Io<marker::Configuration>,
        client: &ClientInfo,
    ) -> Result<Relayed, NetError> {
        let mut instance = self.pending.acknowledge().await?;
        login::introduce(&mut instance, client).await?;
        Ok(Relayed {
            client: io.into_connection(frame_limit::PLAY),
            instance,
            name: self.name,
        })
    }
}

/// Logs a player who is on another instance in on the external one.
pub(crate) async fn log_in(
    name: String,
    to: &Target,
    player: &Profile,
    connection: &ConnectionInfo,
    timeout: Duration,
) -> Result<LoggedIn, Text> {
    let hello = Intention {
        protocol_version: VarInt(connection.protocol),
        host_name: BoundedString::truncated(&connection.host),
        port: connection.port,
        intention: Intent::Login,
    };
    let forwarded = Forwarded::new(connection.remote_ip, player.clone());
    match attempt(&name, to, &hello, &forwarded, timeout).await {
        Ok(joined) => Ok(LoggedIn {
            pending: joined.pending,
            name,
        }),
        Err(Some(e)) => Err(e.told(&name)),
        Err(None) => Err(Text::plain(format!("The instance {name} does not answer."))),
    }
}

/// Logs `player` in on the instance `name`, and logs why it did not take them.
/// The error is `None` when the instance did not answer in `timeout`.
async fn attempt(
    name: &str,
    to: &Target,
    hello: &Intention,
    player: &Forwarded,
    timeout: Duration,
) -> Result<login::Joined, Option<login::Failure>> {
    match tokio::time::timeout(timeout, login::run(to, hello, player)).await {
        Ok(Ok(joined)) => Ok(joined),
        Ok(Err(e)) => {
            tracing::warn!(
                user.name = %player.profile.name,
                service.peer.name = %name,
                exception.message = %e,
                "cannot join"
            );
            Err(Some(e))
        }
        Err(_) => {
            tracing::warn!(
                user.name = %player.profile.name,
                service.peer.name = %name,
                "cannot join: no answer in {timeout:?}"
            );
            Err(None)
        }
    }
}

/// Logs the player in on `to` and ends the login of the client with the
/// instance's answer. A player whom the instance does not take is told why.
pub(crate) async fn join(
    mut io: Io<marker::Login>,
    ctx: &Arc<EdgeContext>,
    hello: &Intention,
    player: &Forwarded,
    to: External,
) -> Result<Relayed, EdgeError> {
    let timeout = ctx.settings.handshake_timeout;
    let joined = match attempt(&to.name, &to.target, hello, player, timeout).await {
        Ok(joined) => joined,
        Err(failure) => {
            let reason = match failure {
                Some(e) => e.shown(&to.name),
                None => plain(&format!("The instance {} does not answer.", to.name)),
            };
            return Err(disconnect(&mut io, reason).await);
        }
    };
    let client = finish(io, joined.profile, joined.session_id, ctx).await?;
    // The instance starts its configuration only now, when the client can take it.
    let instance = joined.pending.acknowledge().await?;
    tracing::info!(
        user.name = %player.profile.name,
        service.peer.name = %to.name,
        "joined an external instance"
    );
    Ok(Relayed {
        client: client.into_connection(frame_limit::PLAY),
        instance,
        name: to.name,
    })
}
