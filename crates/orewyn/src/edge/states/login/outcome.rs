//! How the login ends: on a game instance, or on an external one.

use std::net::IpAddr;
use std::sync::Arc;

use super::LoginSlot;
use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::forwarding::Forwarded;
use crate::edge::io::Io;
use crate::edge::states::external::{self, Relayed};
use crate::model::ConnectionInfo;
use crate::net::auth::session::Profile;
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::marker;

/// Where a login ends up.
pub(crate) enum Outcome {
    /// On a game instance, or on this instance.
    Game(Box<LoggedIn>),
    /// On an external instance of a proxy, which the proxy only carries.
    External(Box<Carried>),
}

/// A player who is on an external instance.
pub(crate) struct Carried {
    pub relayed: Box<Relayed>,
    pub profile: Profile,
    /// The address of the client and what it asked for. It says nothing about
    /// itself before the relay.
    pub connection: ConnectionInfo,
    /// The player's place on a proxy, until the connection ends.
    pub place: Option<LoginSlot>,
}

/// A player who finished login.
pub(crate) struct LoggedIn {
    /// The connection, now in the configuration state.
    pub io: Io<marker::Configuration>,
    /// Who the player is.
    pub profile: Profile,
    /// Where the player is, if a proxy said so.
    pub forwarded_ip: Option<IpAddr>,
    /// The player's place until play.
    pub slot: LoginSlot,
    /// The edge of the game instance that serves the player from here on.
    pub ctx: Arc<EdgeContext>,
    /// The player's place on a proxy, until the connection ends.
    pub place: Option<LoginSlot>,
}

/// Ends the login with the answer of an external instance.
pub(super) async fn carry(
    io: Io<marker::Login>,
    ctx: &Arc<EdgeContext>,
    hello: &Intention,
    (profile, connection, place): (Profile, ConnectionInfo, Option<LoginSlot>),
    to: external::External,
) -> Result<Outcome, EdgeError> {
    let player = Forwarded::new(connection.remote_ip, profile);
    let relayed = external::join(io, ctx, hello, &player, to).await?;
    let profile = player.profile;
    let mut connection = connection;
    // A game instance that the player moves to shows its plugins the skin.
    connection.client.skin = super::signed_skin(&profile);
    Ok(Outcome::External(Box::new(Carried {
        relayed: Box::new(relayed),
        profile,
        connection,
        place,
    })))
}
