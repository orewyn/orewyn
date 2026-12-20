//! Runs one connection from the handshake to the end.

use std::sync::Arc;

use loam_auth::session::Profile;
use loam_net::{Admission, Connection};
use loam_protocol::marker;

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::{configuration, handshake, login, play, status};

/// Serves one client until it disconnects, fails, or the instance shuts
/// down. Errors are logged here, not returned: one bad client never
/// affects another.
pub async fn serve(conn: Connection, admission: Admission, ctx: Arc<EdgeContext>) {
    let peer = conn.peer();
    // Before play, shutdown just drops the connection. In play, the state
    // itself tells the player why it ends.
    let before_play = tokio::select! {
        r = until_play(Io::new(conn), admission, &ctx) => r,
        () = ctx.shutdown.cancelled() => Err(EdgeError::Shutdown),
    };
    let result = match before_play {
        Ok(Some((io, profile))) => {
            let r = play::run(io, &ctx, &profile).await;
            tracing::info!(name = %profile.name, "left the game");
            r
        }
        Ok(None) => Ok(()),
        Err(e) => Err(e),
    };
    match result {
        Ok(()) => tracing::debug!(%peer, "connection ended"),
        Err(e) if e.is_quiet() => tracing::debug!(%peer, "connection ended: {e}"),
        Err(e) => tracing::info!(%peer, "connection failed: {e}"),
    }
}

/// Runs the states before play. Returns the play connection and the
/// player's profile, or `None` after a status ping.
async fn until_play(
    io: Io<marker::Handshake>,
    admission: Admission,
    ctx: &EdgeContext,
) -> Result<Option<(Io<marker::Play>, Profile)>, EdgeError> {
    match handshake::run(io, ctx).await? {
        handshake::Next::Status(io) => {
            if let Admission::Refused(_) = admission {
                // A refused status ping just sees the connection close.
                io.close().await;
                return Ok(None);
            }
            status::run(io, ctx).await.map(|()| None)
        }
        handshake::Next::Login(io, hello) => {
            let player = login::run(io, &hello, admission, ctx).await?;
            let profile = player.profile;
            tracing::info!(name = %profile.name, id = %profile.id, "logged in");
            let io = configuration::run(player.io, ctx).await?;
            Ok(Some((io, profile)))
        }
    }
}
