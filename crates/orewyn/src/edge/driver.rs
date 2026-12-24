//! Runs one connection from the handshake to the end.

use std::sync::Arc;

use crate::model::{ConnectionInfo, PlayerProfile};
use crate::net::auth::session::Profile;
use crate::net::{Admission, Connection};
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::marker;
use tokio::time::timeout_at;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::roster::Member;
use crate::edge::states::login::slot::LoginSlot;
use crate::edge::states::{conduct, configuration, handshake, login, play, resource_pack, status};

/// Serves one client until it disconnects, fails, or the instance shuts
/// down. Errors are logged here, not returned: one bad client never
/// affects another.
pub async fn serve(conn: Connection, admission: Admission, ctx: Arc<EdgeContext>) {
    let peer = conn.peer();
    // Before play, shutdown just drops the connection. In play, the state
    // itself tells the player why it ends.
    // The way to play has deadlines, so a client cannot hold a connection
    // and a player's place by sending a packet now and then.
    let before_play = tokio::select! {
        r = Box::pin(before_play(Io::accepted(conn), admission, &ctx, peer.ip())) => r,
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
            let player = PlayerProfile {
                uuid: profile.id,
                name: profile.name.clone(),
            };
            // An earlier connection of the same player ends here.
            let (session, commands) = ctx
                .sessions
                .begin(profile.id, || ctx.link.joined(player, connection));
            let end = play::End {
                commands,
                replaced: session.replaced(),
            };
            let r = play::run(io, &ctx, &profile, end, info, entity_id).await;
            session.end(|| ctx.link.left(profile.id));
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

/// Runs the states before play within `pre-play-timeout-ms`. The time a
/// player reads the code of conduct or loads the resource pack has its own
/// limit and does not count.
async fn before_play(
    io: Io<marker::Handshake>,
    admission: Admission,
    ctx: &EdgeContext,
    remote_ip: std::net::IpAddr,
) -> Result<Option<(Io<marker::Play>, Profile, ConnectionInfo)>, EdgeError> {
    let after = ctx.settings.pre_play_timeout;
    let mut deadline = tokio::time::Instant::now() + after;
    let late = |_| EdgeError::Timeout {
        waiting_for: "the client to reach play",
        after,
    };
    let joining = until_asked(io, admission, ctx, remote_ip);
    let Some(mut joining) = timeout_at(deadline, joining).await.map_err(late)?? else {
        return Ok(None);
    };
    let asked = tokio::time::Instant::now();
    conduct::wait(&mut joining.io, ctx, &mut joining.connection.client).await?;
    resource_pack::offer(&mut joining.io, ctx, &mut joining.connection.client).await?;
    deadline += asked.elapsed();
    // A ban or the whitelist may have changed while the player was reading.
    let remote_ip = joining.connection.remote_ip;
    let access = &ctx.settings.access;
    if let Some(refused) = access.refusal(joining.profile.id, remote_ip) {
        configuration::disconnect(&mut joining.io, "You may no longer join").await;
        return Err(EdgeError::Refused(format!("{refused:?}")));
    }
    let finish = configuration::finish(joining.io, ctx, &mut joining.connection.client);
    let io = timeout_at(deadline, finish).await.map_err(late)??;
    joining.slot.reached_play();
    Ok(Some((io, joining.profile, joining.connection)))
}

/// A player in configuration who is not yet through it.
struct Joining<'a> {
    io: Io<marker::Configuration>,
    profile: Profile,
    connection: ConnectionInfo,
    /// Ends the login if the connection does not reach play.
    slot: LoginSlot<'a>,
}

/// Runs the states up to what the player is asked, or returns `None` after a
/// status ping.
async fn until_asked(
    io: Io<marker::Handshake>,
    admission: Admission,
    ctx: &EdgeContext,
    remote_ip: std::net::IpAddr,
) -> Result<Option<Joining<'_>>, EdgeError> {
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
            // The slot ends the login if configuration fails or a deadline passes.
            let (io, client) = configuration::begin(player.io, ctx).await?;
            connection.client = client;
            Ok(Some(Joining {
                io,
                profile,
                connection,
                slot: player.slot,
            }))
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
        client: crate::model::ClientInfo::default(),
        operator: 0,
    }
}
