//! The play state: the world, keep-alives and what ends it.

use std::time::Instant;

use crate::model::{ConnectionInfo, PlayerCommand, Travel};

use crate::edge::rate::PacketBudget;
use crate::edge::states::budget;
use crate::edge::states::chat::ChatGate;
use crate::edge::states::control::Control;
use crate::edge::states::idle::Idle;
use crate::edge::states::inbound;
use crate::edge::states::switch::{Moves, Next};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::PlayerInfoUpdate;
use crate::protocol::generated::types::{GameType, PlayerInfoAdd, PlayerInfoEntry};
use crate::protocol::{Masked, MaskedVec, marker};
use tokio::sync::mpsc;

use crate::net::auth::session::Profile;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world;

mod limits;

use self::limits::{disconnect, keep_alive, within_budget, within_idle_limit};

/// The most packets that one wake-up handles before the other work of the connection
/// (commands, chunks, keep-alives) gets its turn.
const PACKETS_PER_WAKE: u32 = 32;

/// What ends a connection in play from the outside.
pub(crate) struct End {
    /// What the kernel wants the client to show. Closed when the kernel drops the player.
    pub commands: mpsc::Receiver<PlayerCommand>,
    /// Cancelled when the player logs in again on another connection.
    pub replaced: tokio_util::sync::CancellationToken,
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
) -> Result<Next, EdgeError> {
    let End {
        mut commands,
        replaced,
    } = end;
    let _online = ctx.shared.join();
    let mut moves = Moves::new();
    let mut gate = ChatGate::new();
    let mut control = Control::new(entity_id);
    enter(io, ctx, profile, &mut control).await?;
    let s = &ctx.settings;
    let (mut ticker, mut chunk_tick) = timers(s.keep_alive_interval);
    let mut pending: Option<(i64, Instant)> = None;
    // Registered once: each registration takes the lock that every connection shares.
    let shutdown = ctx.shutdown.cancelled();
    tokio::pin!(shutdown);
    let mut listed_elsewhere = ctx.shared.directory.subscribe();
    listed_elsewhere.mark_changed();
    let start = Instant::now();
    let mut heard = start;
    let mut rate = PacketBudget::new(s.max_packets_per_second, start);
    let mut idle = Idle::new(start);
    loop {
        tokio::select! {
            () = &mut shutdown => {
                disconnect(io, "multiplayer.disconnect.server_shutdown").await;
                return Err(EdgeError::Shutdown);
            }
            () = replaced.cancelled() => {
                disconnect(io, "multiplayer.disconnect.duplicate_login").await;
                return Err(EdgeError::Refused("logged in from another connection".into()));
            }
            command = commands.recv(), if !moves.lost() => match command {
                Some(PlayerCommand::Travel(Travel::Switch { instance })) => {
                    moves.ask(io, ctx, &instance, (profile, connection)).await?;
                }
                Some(c) => control.run(io, ctx, profile.id, c).await?,
                // On a proxy, a player whose game instance is lost moves to another one.
                None => moves.dropped(io, ctx).await?,
            },
            event = moves.wait() => {
                if let Some(next) = moves.handle(event, io, ctx, &mut control, (profile, connection)).await? {
                    return Ok(next);
                }
            }
            Ok(()) = listed_elsewhere.changed() => control.others.merge(io, ctx, profile.id).await?,
            _ = chunk_tick.tick(), if !moves.lost() && control.chunks.is_due() => control.chunks.pump(io, ctx).await?,
            _ = ticker.tick() => keep_alive(io, ctx, (start, heard), &mut pending).await?,
            _ = idle.check.tick() => within_idle_limit(io, ctx, &idle).await?,
            packet = io.next(budget::decode) => {
                heard = Instant::now();
                // What arrived with it is handled in this wake-up, up to a limit that
                // lets the other branches run.
                let mut next = Some(packet?);
                let mut left = PACKETS_PER_WAKE;
                while let Some(packet) = next {
                    within_budget(io, (&mut rate, &mut idle), &packet, heard).await?;
                    if let Serverbound::CookieResponse(c) = &packet {
                        moves.cookie(c);
                    }
                    let op = ctx.settings.access.level(profile.id) > 0;
                    // Nothing can answer for a game instance that is lost.
                    let kick = if moves.lost() { None } else {
                        inbound::answer(io, ctx, profile, (&mut gate, op), &mut control, &packet).await?
                    };
                    if let Some(key) = kick {
                        disconnect(io, key).await;
                        return Err(EdgeError::Refused(key.to_owned()));
                    }
                    inbound::incoming(ctx, profile, &mut control, &mut connection.client, &mut pending, packet);
                    left -= 1;
                    next = if left == 0 { None } else { io.buffered(budget::decode)? };
                }
            }
        }
    }
}

/// The timers of keep-alives and of chunks.
fn timers(period: std::time::Duration) -> (tokio::time::Interval, tokio::time::Interval) {
    // The first keep-alive waits one interval, as in vanilla. A vanilla client reads play
    // packets before it can send them, and answers a keep-alive on the spot: one sent at once
    // fails in its encoder and ends the connection (ADR 0286).
    let ticker = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    let mut chunk_tick = tokio::time::interval(std::time::Duration::from_millis(50));
    // The interval only runs while chunks wait: ticks missed meanwhile are not made up for.
    chunk_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    (ticker, chunk_tick)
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
    world::join(io, ctx, control.entity_id, world).await?;
    show_in_tab_list(io, profile).await?;
    control.others.listed_self(profile.id);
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
