//! A connection in play, from one game instance to the next.

use std::sync::Arc;

use crate::model::{ConnectionInfo, PlayerCommand, PlayerProfile};
use crate::net::auth::session::Profile;
use crate::protocol::marker;
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::roster::Member;
use crate::edge::sessions::Session;
use crate::edge::states::play;
use crate::edge::states::switch::{self, Next};

/// Plays until the connection ends. Each switch leaves one game instance and
/// joins the next on the same connection.
pub(super) async fn run(
    io: Io<marker::Play>,
    ctx: Arc<EdgeContext>,
    profile: &Profile,
    connection: ConnectionInfo,
) -> Result<(), EdgeError> {
    let shared = Arc::clone(&ctx.shared);
    let player = PlayerProfile {
        uuid: profile.id,
        name: profile.name.clone(),
    };
    let entity_id = list(&ctx, profile, &connection);
    // An earlier connection of the same player ends here.
    let joined = || ctx.link.joined(player.clone(), connection.clone());
    let (session, mut commands) = shared.sessions.begin(profile.id, ctx.session_id, joined);
    let mut stay = Stay {
        ctx,
        session,
        entity_id,
        connection,
    };
    let mut io = io;
    let result = loop {
        let end = play::End {
            commands,
            replaced: stay.session.replaced(),
        };
        let (ctx, id) = (&stay.ctx, stay.entity_id);
        let next = play::run(&mut io, ctx, profile, end, &mut stay.connection, id).await;
        let next = match next {
            Ok(next) => next,
            Err(e) => break Err(e),
        };
        stay.session.leave(|| stay.ctx.link.left(profile.id));
        stay.ctx.roster.remove(profile.id, stay.entity_id);
        (io, commands) = match go(io, next, &mut stay, profile, &player).await {
            Ok(there) => there,
            Err(e) => {
                stay.session.end(|| {});
                return Err(e);
            }
        };
    };
    stay.session.end(|| stay.ctx.link.left(profile.id));
    stay.ctx.roster.remove(profile.id, stay.entity_id);
    tracing::info!(name = %profile.name, "left the game");
    result
}

/// Where a connection is.
struct Stay<'a> {
    ctx: Arc<EdgeContext>,
    session: Session<'a>,
    entity_id: i32,
    connection: ConnectionInfo,
}

/// Puts the player in the roster, before the kernel can name them to others,
/// and returns their entity ID.
fn list(ctx: &EdgeContext, profile: &Profile, connection: &ConnectionInfo) -> i32 {
    let entity_id = ctx.shared.entity_id();
    ctx.roster.add(Member {
        entity_id,
        profile: profile.clone(),
        skin_parts: connection.client.skin_parts,
        allows_listing: connection.client.allows_listing,
        vanished: false,
    });
    entity_id
}

/// Takes a player who left one game instance to the next.
async fn go(
    io: Io<marker::Play>,
    next: Next,
    stay: &mut Stay<'_>,
    profile: &Profile,
    player: &PlayerProfile,
) -> Result<(Io<marker::Play>, mpsc::Receiver<PlayerCommand>), EdgeError> {
    let Next { ctx, slot } = next;
    let replaced = stay.session.replaced();
    let after = ctx.settings.pre_play_timeout;
    // As before play, a duplicate login or a shutdown here only closes the connection.
    let io = tokio::select! {
        done = timeout(after, switch::reconfigure(io, &ctx, &mut stay.connection.client)) => {
            done.map_err(|_| EdgeError::Timeout { waiting_for: "the client to reach play", after })??
        }
        () = replaced.cancelled() => return Err(taken()),
        () = ctx.shutdown.cancelled() => return Err(EdgeError::Shutdown),
    };
    stay.entity_id = list(&ctx, profile, &stay.connection);
    stay.connection.operator = ctx.settings.access.level(profile.id);
    let joined = || ctx.link.joined(player.clone(), stay.connection.clone());
    let Some(commands) = stay.session.arrive(ctx.session_id, joined) else {
        ctx.roster.remove(profile.id, stay.entity_id);
        return Err(taken());
    };
    slot.reached_play();
    tracing::info!(name = %profile.name, "moved to another instance");
    stay.ctx = ctx;
    Ok((io, commands))
}

fn taken() -> EdgeError {
    EdgeError::Refused("logged in from another connection".into())
}
