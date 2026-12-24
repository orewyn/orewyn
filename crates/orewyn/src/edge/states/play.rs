//! The play state: an empty void world and keep-alives.

use std::time::Instant;

use crate::model::{ClientInfo, PlayerCommand};

use crate::edge::rate::PacketBudget;
use crate::edge::states::budget;
use crate::edge::states::chat::ChatGate;
use crate::edge::states::control::Control;
use crate::edge::states::inbound;
use crate::protocol::generated::play::clientbound::{Disconnect, KeepAlive, PlayerInfoUpdate};
use crate::protocol::generated::types::{GameType, PlayerInfoAdd, PlayerInfoEntry};
use crate::protocol::{Masked, MaskedVec, TextComponent, marker};
use tokio::sync::mpsc;

use crate::net::auth::session::Profile;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::states::world;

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
/// client leaves, stops answering, or the instance shuts down.
pub(crate) async fn run(
    mut io: Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    end: End,
    mut info: ClientInfo,
    entity_id: i32,
) -> Result<(), EdgeError> {
    let End {
        mut commands,
        replaced,
    } = end;
    let _online = ctx.join();
    let mut gate = ChatGate::new();
    let mut control = Control::new(entity_id);
    let Some(first) = ctx.settings.worlds.default_world() else {
        return Err(EdgeError::Setup(
            "the default world is not configured".into(),
        ));
    };
    let first = &ctx.settings.spawns.apply(first);
    world::join(&mut io, ctx, entity_id, first).await?;
    show_in_tab_list(&mut io, profile).await?;
    world::arrive(&mut io, first, &mut control.teleports).await?;
    let s = &ctx.settings;
    // The first keep-alive waits one interval, as in vanilla. A vanilla client reads play
    // packets before it can send them, and answers a keep-alive on the spot: one sent at once
    // fails in its encoder and ends the connection (ADR 0286).
    let period = s.keep_alive_interval;
    let mut ticker = tokio::time::interval_at(tokio::time::Instant::now() + period, period);
    let mut pending: Option<(i64, Instant)> = None;
    let mut chunk_tick = tokio::time::interval(std::time::Duration::from_millis(50));
    // The interval only runs while chunks wait: ticks missed meanwhile are not made up for.
    chunk_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // One registration for the whole connection: each new one takes the lock that every
    // connection shares.
    let shutdown = ctx.shutdown.cancelled();
    tokio::pin!(shutdown);
    let start = Instant::now();
    let mut heard = start;
    let mut rate = PacketBudget::new(s.max_packets_per_second, start);
    loop {
        tokio::select! {
            () = &mut shutdown => {
                disconnect(&mut io, "multiplayer.disconnect.server_shutdown").await;
                return Err(EdgeError::Shutdown);
            }
            () = replaced.cancelled() => {
                disconnect(&mut io, "multiplayer.disconnect.duplicate_login").await;
                return Err(EdgeError::Refused("logged in from another connection".into()));
            }
            command = commands.recv() => match command {
                Some(c) => control.run(&mut io, ctx, profile.id, c).await?,
                // A closed queue never waits: without this the loop would spin.
                None => return Err(EdgeError::Dropped),
            },
            _ = chunk_tick.tick(), if control.chunks.is_due() => control.chunks.pump(&mut io, ctx).await?,
            _ = ticker.tick() => {
                if heard.elapsed() >= s.keep_alive_timeout {
                    // The client sends nothing at all: the read has no timer of its own.
                    disconnect(&mut io, "disconnect.timeout").await;
                    return Err(EdgeError::Timeout { waiting_for: "a play packet", after: s.keep_alive_timeout });
                }
                if let Some((_, sent)) = pending {
                    if sent.elapsed() >= s.keep_alive_timeout {
                        disconnect(&mut io, "disconnect.timeout").await;
                        return Err(EdgeError::Timeout { waiting_for: "a keep-alive", after: s.keep_alive_timeout });
                    }
                } else {
                    let id = i64::try_from(start.elapsed().as_millis()).unwrap_or(i64::MAX);
                    io.send(&KeepAlive { id }).await?;
                    pending = Some((id, Instant::now()));
                }
            }
            packet = io.next(budget::decode) => {
                heard = Instant::now();
                // What arrived with it is handled in this wake-up, up to a limit that
                // lets the other branches run.
                let mut next = Some(packet?);
                let mut left = PACKETS_PER_WAKE;
                while let Some(packet) = next {
                    within_budget(&mut io, &mut rate).await?;
                    let op = ctx.settings.access.level(profile.id) > 0;
                    let kick = inbound::answer(&mut io, ctx, profile, (&mut gate, op), &mut control, &packet).await?;
                    if let Some(key) = kick {
                        disconnect(&mut io, key).await;
                        return Err(EdgeError::Refused(key.to_owned()));
                    }
                    inbound::incoming(ctx, profile, &mut control, &mut info, &mut pending, packet);
                    left -= 1;
                    next = if left == 0 { None } else { io.buffered(budget::decode)? };
                }
            }
        }
    }
}

/// Disconnects a client that sends packets faster than its budget.
async fn within_budget(
    io: &mut Io<marker::Play>,
    rate: &mut PacketBudget,
) -> Result<(), EdgeError> {
    if rate.take(Instant::now()) {
        return Ok(());
    }
    disconnect(io, "disconnect.spam").await;
    Err(EdgeError::Flood {
        per_second: rate.per_second(),
    })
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

/// Sends a translated disconnect reason and ends the stream.
async fn disconnect(io: &mut Io<marker::Play>, key: &str) {
    let reason = TextComponent::from_nbt(crate::protocol::Nbt::Compound(
        crate::protocol::NbtCompound::default()
            .with("translate", crate::protocol::Nbt::String(key.into())),
    ));
    if let Ok(reason) = reason {
        let _ = io.send(&Disconnect { reason }).await;
    }
    io.shutdown().await;
}
