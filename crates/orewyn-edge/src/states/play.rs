//! The play state: the world, keep-alives and what ends it.

use std::time::{Duration, Instant};

use crate::model::{BlockPlace, CombatCommand, ConnectionInfo, PlayerCommand};

use crate::edge::rate::PacketBudget;
use crate::edge::states::budget;
use crate::edge::states::chat::ChatGate;
use crate::edge::states::control::Control;
use crate::edge::states::handover::Handover;
use crate::edge::states::health;
use crate::edge::states::idle::Idle;
use crate::edge::states::kick;
use crate::edge::states::switch::{Moves, Next};
use crate::protocol::generated::play::clientbound::PlayerInfoUpdate;
use crate::protocol::generated::types::{GameType, PlayerInfoAdd, PlayerInfoEntry};
use crate::protocol::{Masked, MaskedVec, marker};
use tokio::sync::mpsc;

use crate::net::auth::session::Profile;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world;

mod batch;
mod limits;
mod wake;

use self::batch::Batch;
use self::limits::{disconnect, keep_alive, part, within_idle_limit};
use self::wake::Inbound;

/// The most packets that one wake-up handles before the other work of the connection
/// (commands, chunks, keep-alives) gets its turn.
const PACKETS_PER_WAKE: u32 = 32;

/// What ends a connection in play from the outside.
pub(crate) struct End {
    /// What the kernel wants the client to show. Closed when the kernel drops the player.
    pub commands: mpsc::Receiver<PlayerCommand>,
    /// Cancelled when the player logs in again on another connection.
    pub replaced: tokio_util::sync::CancellationToken,
    /// What the client holds of the instance before, on a seamless move.
    pub handover: Option<Box<Handover>>,
}

/// Puts the player in the world and keeps the connection alive until the
/// client leaves, stops answering, or the instance shuts down. On a proxy it
/// also ends when the player is to move to another instance, which this
/// returns: when it is asked for, or when the link to their game instance ends.
pub(crate) async fn run(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    end: End,
    connection: &mut ConnectionInfo,
    entity_id: i32,
) -> Result<(Next, Option<Box<Handover>>), EdgeError> {
    let End {
        mut commands,
        replaced,
        handover,
    } = end;
    let _online = ctx.shared.join();
    let mut moves = Moves::new();
    let last_death = first_command(io, ctx, &mut commands, &replaced).await?;
    let (mut control, pending) = match handover {
        None => {
            let mut control = Control::new(entity_id);
            control.last_death = last_death;
            enter(io, ctx, profile, &mut control).await?;
            (control, None)
        }
        Some(from) => {
            let who = (profile.id, connection.operator);
            let pending = from.pending;
            (from.arrive(io, ctx, who, last_death).await?, pending)
        }
    };
    let s = &ctx.settings;
    let (mut ticker, mut chunk_tick) = timers(s.keep_alive_interval);
    // Registered once: each registration takes the lock that every connection shares.
    let shutdown = ctx.shutdown.cancelled();
    tokio::pin!(shutdown);
    let mut listed_elsewhere = ctx.shared.directory.subscribe();
    listed_elsewhere.mark_changed();
    let mut sessions = ctx.roster.watch_chat_sessions();
    control.relay.muted =
        connection.client.chat_mode != "full" && !connection.client.chat_mode.is_empty();
    let start = Instant::now();
    let mut heard = start;
    let mut inbound = Inbound {
        gate: ChatGate::new(),
        rate: PacketBudget::new(s.max_packets_per_second, start),
        idle: Idle::new(start),
        pending,
        meter: ctx.link.meter(profile.id),
        burst: health::Burst::default(),
    };
    let mut batch = Batch::new(ctx);
    loop {
        tokio::select! {
            () = &mut shutdown => {
                part(io, ctx.shared.successor()).await;
                return Err(EdgeError::Shutdown);
            }
            () = replaced.cancelled() => return Err(taken_over(io).await),
            command = commands.recv(), if !moves.lost() => {
                // The kernel closes the queue of a connection that another login replaced.
                // Both branches can be ready at once, and `select!` takes either.
                if command.is_none() && replaced.is_cancelled() {
                    return Err(taken_over(io).await);
                }
                let with = (&mut control, &mut moves);
                let who = (profile, &*connection);
                batch.commands(io, ctx, with, who, (command, &mut commands)).await?;
            }
            () = batch.tick_over(), if batch.waits() => io.flush().await?,
            event = moves.wait() => {
                if let Some(next) = moves.handle(event, io, ctx, &mut control, (profile, connection)).await? {
                    let handover = next.seamless().then(|| {
                        Box::new(Handover {
                            control: std::mem::take(&mut control),
                            pending: inbound.pending,
                            chat_session: ctx.roster.chat_session(profile.id),
                        })
                    });
                    return Ok((next, handover));
                }
            }
            Ok(()) = sessions.changed() => {
                io.hold();
                control.others.tell_sessions(io, ctx).await?;
                batch.written(io).await?;
            }
            Ok(()) = listed_elsewhere.changed() => {
                io.hold();
                control.others.merge(io, ctx, profile.id).await?;
                batch.written(io).await?;
            }
            _ = chunk_tick.tick(), if !moves.lost() && control.chunks.is_due() => control.chunks.pump(io, ctx).await?,
            _ = ticker.tick() => keep_alive(io, ctx, (start, heard), (&mut inbound.pending, &inbound.meter)).await?,
            _ = inbound.idle.check.tick() => within_idle_limit(io, ctx, &inbound.idle).await?,
            packet = io.next(budget::decode) => {
                heard = Instant::now();
                let who = (profile, &mut *connection);
                inbound.wake(io, ctx, who, (&mut control, &moves), (packet?, heard)).await?;
            }
        }
    }
}

/// Tells the client that the player logged in on another connection, which ends this one.
async fn taken_over(io: &mut Io<marker::Play>) -> EdgeError {
    disconnect(io, "multiplayer.disconnect.duplicate_login").await;
    EdgeError::Refused("logged in from another connection".into())
}

/// The timers of keep-alives and of chunks.
fn timers(period: Duration) -> (tokio::time::Interval, tokio::time::Interval) {
    // The first keep-alive waits one interval, as in vanilla. A vanilla client reads play
    // packets before it can send them, and answers a keep-alive on the spot: one sent at once
    // fails in its encoder and ends the connection (ADR-0192).
    let ticker = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    let mut chunk_tick = tokio::time::interval(Duration::from_millis(50));
    // The interval only runs while chunks wait: ticks missed meanwhile are not made up for.
    chunk_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    (ticker, chunk_tick)
}

/// How long the join packet waits for the kernel. A client gives up on a silent connection
/// after 30 seconds, and the kernel may take longer than that to take a player, such as
/// while the lease of a killed instance runs out.
const FIRST_COMMAND_WAIT: Duration = Duration::from_secs(5);

/// Waits for the kernel's first command of a player, which says where it last died: the
/// join packet says so too. A kick in its place ends the connection with its reason. After
/// [`FIRST_COMMAND_WAIT`] the client joins without it, and the command reaches it with the
/// next respawn.
async fn first_command(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    commands: &mut mpsc::Receiver<PlayerCommand>,
    replaced: &tokio_util::sync::CancellationToken,
) -> Result<Option<BlockPlace>, EdgeError> {
    let first = tokio::time::timeout(FIRST_COMMAND_WAIT, commands.recv());
    match ctx.shutdown.run_until_cancelled(first).await {
        Some(Err(_late)) => Ok(None),
        Some(Ok(Some(PlayerCommand::Combat(CombatCommand::LastDeath(at))))) => Ok(at),
        Some(Ok(Some(PlayerCommand::Kick(reason)))) => kick::kick(io, &reason).await.map(|()| None),
        Some(Ok(Some(PlayerCommand::Disconnect(reason)))) => {
            kick::disconnect(io, &reason).await.map(|()| None)
        }
        None => Err(EdgeError::Shutdown),
        Some(Ok(None)) if replaced.is_cancelled() => Err(taken_over(io).await),
        Some(Ok(_)) => Err(EdgeError::Setup(
            "the kernel did not take the player".into(),
        )),
    }
}

/// Shows the client its world and itself.
async fn enter(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    control: &mut Control,
) -> Result<(), EdgeError> {
    let Some(first) = ctx.settings.worlds.default_world() else {
        return Err(EdgeError::Setup(
            "the default world is not configured".into(),
        ));
    };
    let world = &ctx.settings.spawns.apply(first);
    let died = control.last_death.as_ref();
    world::join(io, ctx, control.entity_id, world, died).await?;
    show_in_tab_list(io, profile).await?;
    control.others.listed_self(profile.id);
    control.place.enter(ctx, &world.id);
    world::arrive(io, world, &mut control.teleports).await
}

/// Adds the player to its own tab list as a listed spectator. The client
/// reads its game mode from this entry; without it, the client is no
/// spectator and waits up to 30 seconds for the chunk under it. It must
/// come before `level_chunks_load_start`.
async fn show_in_tab_list(io: &mut Io<marker::Play>, profile: &Profile) -> Result<(), EdgeError> {
    let wire = super::login::wire_profile(profile);
    let entry = PlayerInfoEntry {
        profile_id: wire.id,
        add_player: Some(PlayerInfoAdd {
            name: wire.name,
            properties: wire.properties,
        }),
        chat_session: None,
        game_mode: Some(GameType::Spectator),
        listed: Some(true),
        latency: None,
        display_name: None,
        list_order: None,
        show_hat: None,
    };
    let entries = MaskedVec::new(entry.mask(), vec![entry])
        .ok_or_else(|| EdgeError::Setup("tab list entry".into()))?;
    io.send(&PlayerInfoUpdate { entries }).await
}

#[cfg(test)]
mod tests;
