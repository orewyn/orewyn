//! Runs one connection from the handshake to the end.

use std::sync::Arc;

use crate::model::ConnectionInfo;
use crate::net::auth::session::Profile;
use crate::net::{Admission, Connection};
use crate::protocol::generated::handshake::serverbound::Intention;
use crate::protocol::marker;
use tokio::time::timeout_at;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::login::slot::LoginSlot;

mod stay;
use crate::edge::states::{conduct, configuration, handshake, login, resource_pack, status};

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
        Ok(Some(Arrival::External(there))) => {
            let login::Carried {
                relayed,
                profile,
                connection,
                place,
            } = *there;
            let start = stay::Start::External(relayed);
            let result = stay::run(start, Arc::clone(&ctx), &profile, connection).await;
            drop(place);
            result
        }
        Ok(Some(Arrival::Game(player))) => {
            let Arrived {
                io,
                profile,
                connection,
                ctx,
                place,
            } = *player;
            let result =
                stay::run(stay::Start::Game(Box::new(io)), ctx, &profile, connection).await;
            // The proxy's plugins count the player until here.
            drop(place);
            result
        }
        Ok(None) => Ok(()),
        Err(e) => Err(e),
    };
    match result {
        Ok(()) => {
            tracing::debug!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                "connection ended"
            );
        }
        Err(e) if e.is_quiet() => {
            tracing::debug!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                exception.message = %e,
                "connection ended"
            );
        }
        Err(e) => {
            tracing::info!(
                network.peer.address = %peer.ip(),
                network.peer.port = peer.port(),
                exception.message = %e,
                "connection failed"
            );
        }
    }
}

/// How the states before play end.
enum Arrival {
    /// The player is in play.
    Game(Box<Arrived>),
    /// The player is on an external instance.
    External(Box<login::Carried>),
}

/// A player who reached play.
struct Arrived {
    io: Io<marker::Play>,
    profile: Profile,
    connection: ConnectionInfo,
    /// The edge of their game instance.
    ctx: Arc<EdgeContext>,
    /// Their place on a proxy, until the connection ends.
    place: Option<LoginSlot>,
}

/// Runs the states before play within `pre-play-timeout-ms`. The time a
/// player reads the code of conduct or loads the resource pack has its own
/// limit and does not count.
async fn before_play(
    io: Io<marker::Handshake>,
    admission: Admission,
    ctx: &Arc<EdgeContext>,
    remote_ip: std::net::IpAddr,
) -> Result<Option<Arrival>, EdgeError> {
    let after = ctx.settings.pre_play_timeout;
    let mut deadline = tokio::time::Instant::now() + after;
    let late = |_| EdgeError::Timeout {
        waiting_for: "the client to reach play",
        after,
    };
    let joining = until_asked(io, admission, ctx, remote_ip);
    let mut joining = match Box::pin(timeout_at(deadline, joining))
        .await
        .map_err(late)??
    {
        Some(Asked::Game(joining)) => joining,
        Some(Asked::External(there)) => return Ok(Some(Arrival::External(there))),
        None => return Ok(None),
    };
    let ctx = &joining.ctx;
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
    Ok(Some(Arrival::Game(Box::new(Arrived {
        io,
        profile: joining.profile,
        connection: joining.connection,
        ctx: joining.ctx,
        place: joining.place,
    }))))
}

/// What the client has said when the player may be asked.
enum Asked {
    Game(Box<Joining>),
    External(Box<login::Carried>),
}

/// A player in configuration who is not yet through it.
struct Joining {
    io: Io<marker::Configuration>,
    profile: Profile,
    connection: ConnectionInfo,
    /// Ends the login if the connection does not reach play.
    slot: LoginSlot,
    /// The edge of their game instance.
    ctx: Arc<EdgeContext>,
    /// Their place on a proxy.
    place: Option<LoginSlot>,
}

/// Runs the states up to what the player is asked, or returns `None` after a
/// status ping.
async fn until_asked(
    io: Io<marker::Handshake>,
    admission: Admission,
    ctx: &Arc<EdgeContext>,
    remote_ip: std::net::IpAddr,
) -> Result<Option<Asked>, EdgeError> {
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
            let timer = ctx.link.instruments.login();
            let outcome = login::run(io, &hello, connection.clone(), admission, ctx).await;
            timer.ended(outcome.as_ref().err().map(EdgeError::class));
            let player = match outcome? {
                login::Outcome::Game(player) => *player,
                login::Outcome::External(there) => {
                    return Ok(Some(Asked::External(there)));
                }
            };
            let profile = player.profile;
            if let Some(ip) = player.forwarded_ip {
                connection.remote_ip = ip;
            }
            let ctx = player.ctx;
            connection.operator = ctx.settings.access.level(profile.id);
            connection.client.skin = login::signed_skin(&profile);
            tracing::info!(
                user.name = %profile.name,
                user.id = %profile.id,
                network.peer.address = %connection.remote_ip,
                "logged in"
            );
            // The slot ends the login if configuration fails or a deadline passes.
            let io = configuration::begin(player.io, &ctx, &mut connection.client).await?;
            Ok(Some(Asked::Game(Box::new(Joining {
                io,
                profile,
                connection,
                slot: player.slot,
                ctx,
                place: player.place,
            }))))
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
