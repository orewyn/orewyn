//! A connection in play, from one instance to the next.

use std::sync::Arc;

use crate::model::{ConnectionInfo, PlayerCommand, PlayerProfile};
use crate::net::auth::session::Profile;
use crate::protocol::{Uuid, marker};
use tokio::sync::mpsc;
use tokio::time::timeout;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::roster::Member;
use crate::edge::sessions::Session;
use crate::edge::states::external::{self, Carried, Relayed};
use crate::edge::states::handover::Handover;
use crate::edge::states::switch::{self, Next};
use crate::edge::states::{configuration, play};

/// Where a connection enters play.
pub(super) enum Start {
    /// On a game instance, or on this instance.
    Game(Box<Io<marker::Play>>),
    /// On an external instance of a proxy.
    External(Box<Relayed>),
}

/// Plays until the connection ends. Each switch leaves one instance and joins
/// the next on the same connection. `ctx` is the edge of the game instance
/// that the player starts on, or any edge of the proxy for an external one.
pub(super) async fn run(
    start: Start,
    ctx: Arc<EdgeContext>,
    profile: &Profile,
    connection: ConnectionInfo,
) -> Result<(), EdgeError> {
    let shared = Arc::clone(&ctx.shared);
    let player = PlayerProfile {
        uuid: profile.id,
        name: profile.name.clone(),
    };
    // An earlier connection of the same player ends here.
    let (session, mut at) = match start {
        Start::Game(io) => {
            let io = *io;
            let entity_id = list(&ctx, profile, &connection, None);
            let joined = || ctx.link.joined(player.clone(), connection.clone());
            let (session, commands) = shared.sessions.begin(profile.id, ctx.session_id, joined);
            let there = Game {
                io,
                entity_id,
                commands,
                handover: None,
            };
            (session, At::Game(Box::new(there)))
        }
        Start::External(relayed) => {
            let (session, ()) = shared.sessions.begin(profile.id, Uuid::nil(), || ());
            (session, At::External(relayed))
        }
    };
    let mut stay = Stay {
        ctx,
        session,
        connection,
    };
    let result = loop {
        let moving = match at {
            At::Game(there) => on_game(*there, &mut stay, profile).await.map(Some),
            At::External(relayed) => on_external(*relayed, &mut stay, profile).await,
        };
        let (io, next, handover) = match moving {
            Ok(Some(moving)) => moving,
            Ok(None) => break Ok(()),
            Err(e) => break Err(e),
        };
        at = match go(io, (next, handover), &mut stay, profile, &player).await {
            Ok(there) => there,
            Err(e) => break Err(e),
        };
    };
    stay.session.end(|| {});
    tracing::info!(user.name = %profile.name, "left the game");
    result
}

/// Where a connection is.
struct Stay<'a> {
    /// The edge of the game instance that the player is on, or was on last.
    ctx: Arc<EdgeContext>,
    session: Session<'a>,
    connection: ConnectionInfo,
}

enum At {
    Game(Box<Game>),
    External(Box<Relayed>),
}

/// A player in play on a game instance.
struct Game {
    io: Io<marker::Play>,
    entity_id: i32,
    commands: mpsc::Receiver<PlayerCommand>,
    /// What the client holds of the instance before, on a seamless move.
    handover: Option<Box<Handover>>,
}

/// A player on the way to another instance.
type Moving = (Io<marker::Play>, Next, Option<Box<Handover>>);

/// Plays on a game instance, which hears that the player left however it ends.
async fn on_game(there: Game, stay: &mut Stay<'_>, profile: &Profile) -> Result<Moving, EdgeError> {
    let Game {
        mut io,
        entity_id,
        commands,
        handover,
    } = there;
    let end = play::End {
        commands,
        replaced: stay.session.replaced(),
        handover,
    };
    let moved = play::run(
        &mut io,
        &stay.ctx,
        profile,
        end,
        &mut stay.connection,
        entity_id,
    )
    .await;
    stay.session.leave(|| stay.ctx.link.left(profile.id));
    stay.ctx.roster.remove(profile.id, entity_id);
    let (next, handover) = moved?;
    Ok((io, next, handover))
}

/// Carries the player on an external instance.
async fn on_external(
    relayed: Relayed,
    stay: &mut Stay<'_>,
    profile: &Profile,
) -> Result<Option<Moving>, EdgeError> {
    let carried = Carried {
        profile,
        connection: &mut stay.connection,
        replaced: stay.session.replaced(),
    };
    let moving = external::relay(relayed, &stay.ctx, carried).await?;
    if moving.is_some() {
        stay.session.leave(|| {});
    }
    Ok(moving.map(|(io, next)| (io, next, None)))
}

/// Puts the player in the roster, before the kernel can name them to others,
/// and returns their entity ID.
/// A player who stays in play keeps the ID: only a login packet changes it.
fn list(
    ctx: &EdgeContext,
    profile: &Profile,
    connection: &ConnectionInfo,
    keep: Option<i32>,
) -> i32 {
    let entity_id = keep.unwrap_or_else(|| ctx.shared.entity_id());
    ctx.roster.add(Member {
        entity_id,
        profile: profile.clone(),
        skin_parts: connection.client.skin_parts,
        allows_listing: connection.client.allows_listing,
        vanished: false,
    });
    entity_id
}

/// Takes a player who left one instance to the next.
async fn go(
    io: Io<marker::Play>,
    (next, handover): (Next, Option<Box<Handover>>),
    stay: &mut Stay<'_>,
    profile: &Profile,
    player: &PlayerProfile,
) -> Result<At, EdgeError> {
    let ctx = match &next {
        Next::Game { ctx, .. } => Arc::clone(ctx),
        Next::External(_) => Arc::clone(&stay.ctx),
    };
    let replaced = stay.session.replaced();
    let after = ctx.settings.pre_play_timeout;
    let info = &mut stay.connection.client;
    let arrive = async {
        // A seamless move leaves the client in play, with nothing to wait for.
        let next = match next {
            Next::Game { slot, .. } if handover.is_some() => {
                return Ok(Arrived::Game(Box::new(io), slot));
            }
            next => next,
        };
        let mut io = switch::leave_play(io, &ctx, info).await?;
        Ok::<_, EdgeError>(match next {
            Next::Game { slot, .. } => {
                io = configuration::begin(io, &ctx, info).await?;
                Arrived::Game(Box::new(configuration::finish(io, &ctx, info).await?), slot)
            }
            Next::External(there) => Arrived::External(Box::new(there.arrive(io, info).await?)),
        })
    };
    // As before play, a duplicate login or a shutdown here only closes the connection.
    let arrived = tokio::select! {
        done = timeout(after, arrive) => {
            done.map_err(|_| EdgeError::Timeout { waiting_for: "the client to reach play", after })??
        }
        () = replaced.cancelled() => return Err(taken()),
        () = ctx.shutdown.cancelled() => return Err(EdgeError::Shutdown),
    };
    tracing::info!(user.name = %profile.name, "moved to another instance");
    let (io, slot) = match arrived {
        Arrived::External(relayed) => {
            let arrived = stay.session.arrive(Uuid::nil(), || ());
            return arrived.map(|()| At::External(relayed)).ok_or_else(taken);
        }
        Arrived::Game(io, slot) => (*io, slot),
    };
    let keep = handover.as_ref().map(|h| h.entity_id());
    let entity_id = list(&ctx, profile, &stay.connection, keep);
    stay.connection.operator = ctx.settings.access.level(profile.id);
    let joined = || ctx.link.joined(player.clone(), stay.connection.clone());
    let Some(commands) = stay.session.arrive(ctx.session_id, joined) else {
        ctx.roster.remove(profile.id, entity_id);
        return Err(taken());
    };
    slot.reached_play();
    stay.ctx = ctx;
    Ok(At::Game(Box::new(Game {
        io,
        entity_id,
        commands,
        handover,
    })))
}

/// A client that reached the next instance.
enum Arrived {
    Game(Box<Io<marker::Play>>, crate::edge::states::login::LoginSlot),
    External(Box<Relayed>),
}

fn taken() -> EdgeError {
    EdgeError::Refused("logged in from another connection".into())
}
