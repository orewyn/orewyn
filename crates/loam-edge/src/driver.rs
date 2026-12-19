//! Runs one connection from the handshake to the end.

use std::sync::Arc;

use loam_net::{Admission, Connection};

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::{configuration, handshake, login, status};

/// Serves one client until it disconnects, fails, or the instance shuts
/// down. Errors are logged here, not returned: one bad client never
/// affects another.
pub async fn serve(conn: Connection, admission: Admission, ctx: Arc<EdgeContext>) {
    let peer = conn.peer();
    let result = tokio::select! {
        r = run(Io::new(conn), admission, &ctx) => r,
        () = ctx.shutdown.cancelled() => Err(EdgeError::Shutdown),
    };
    match result {
        Ok(()) => tracing::debug!(%peer, "connection ended"),
        Err(e) if e.is_quiet() => tracing::debug!(%peer, "connection ended: {e}"),
        Err(e) => tracing::info!(%peer, "connection failed: {e}"),
    }
}

async fn run(
    io: Io<loam_protocol::marker::Handshake>,
    admission: Admission,
    ctx: &EdgeContext,
) -> Result<(), EdgeError> {
    match handshake::run(io, ctx).await? {
        handshake::Next::Status(io) => {
            if let Admission::Refused(_) = admission {
                // A refused status ping just sees the connection close.
                io.close().await;
                return Ok(());
            }
            status::run(io, ctx).await
        }
        handshake::Next::Login(io, hello) => {
            let player = login::run(io, &hello, admission, ctx).await?;
            tracing::info!(name = %player.profile.name, id = %player.profile.id, "logged in");
            let io = configuration::run(player.io, ctx).await?;
            // ponytail: the play state is the next milestone step; until
            // then the connection ends after configuration.
            io.close().await;
            Ok(())
        }
    }
}
