//! Runs one connection from the handshake to the end.

use std::sync::Arc;

use loam_auth::session::Profile;
use loam_model::{ConnectionInfo, PlayerProfile};
use loam_net::{Admission, Connection};
use loam_protocol::generated::handshake::serverbound::Intention;
use loam_protocol::marker;

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::roster::Member;
use crate::states::{configuration, handshake, login, play, status};

/// Serves one client until it disconnects, fails, or the instance shuts
/// down. Errors are logged here, not returned: one bad client never
/// affects another.
pub async fn serve(conn: Connection, admission: Admission, ctx: Arc<EdgeContext>) {
    let peer = conn.peer();
    // Before play, shutdown just drops the connection. In play, the state
    // itself tells the player why it ends.
    let before_play = tokio::select! {
        r = until_play(Io::new(conn), admission, &ctx, peer.ip()) => r,
        () = ctx.shutdown.cancelled() => Err(EdgeError::Shutdown),
    };
    let result = match before_play {
        Ok(Some((io, profile, connection))) => {
            let info = connection.client.clone();
            let entity_id = ctx.entity_id();
            // In the roster before the kernel can name the player to others.
            ctx.roster.add(Member {
                entity_id,
                profile: profile.clone(),
                skin_parts: info.skin_parts,
            });
            let commands = ctx.link.joined(
                PlayerProfile {
                    uuid: profile.id,
                    name: profile.name.clone(),
                },
                connection,
            );
            let r = play::run(io, &ctx, &profile, commands, info, entity_id).await;
            ctx.link.left(profile.id);
            ctx.roster.remove(profile.id, entity_id);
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
    remote_ip: std::net::IpAddr,
) -> Result<Option<(Io<marker::Play>, Profile, ConnectionInfo)>, EdgeError> {
    match handshake::run(io, ctx).await? {
        handshake::Next::Status(io, hello) => {
            if let Admission::Refused(_) = admission {
                // A refused status ping just sees the connection close.
                io.close().await;
                return Ok(None);
            }
            status::run(io, ctx, connection_info(&hello, remote_ip))
                .await
                .map(|()| None)
        }
        handshake::Next::Login(io, hello) => {
            let mut connection = connection_info(&hello, remote_ip);
            let player = login::run(io, &hello, connection.clone(), admission, ctx).await?;
            let profile = player.profile;
            if let Some(ip) = player.forwarded_ip {
                connection.remote_ip = ip;
            }
            connection.operator = ctx.settings.access.level(profile.id);
            tracing::info!(name = %profile.name, id = %profile.id, ip = %connection.remote_ip, "logged in");
            let io = match configuration::run(player.io, ctx).await {
                Ok((io, client)) => {
                    connection.client = client;
                    io
                }
                Err(e) => {
                    ctx.link.left(profile.id);
                    return Err(e);
                }
            };
            Ok(Some((io, profile, connection)))
        }
    }
}

/// What the handshake said, with the client's address.
fn connection_info(hello: &Intention, remote_ip: std::net::IpAddr) -> ConnectionInfo {
    ConnectionInfo {
        protocol: hello.protocol_version.0,
        host: hello.host_name.as_str().to_owned(),
        port: hello.port,
        remote_ip,
        client: loam_model::ClientInfo::default(),
        operator: 0,
    }
}
