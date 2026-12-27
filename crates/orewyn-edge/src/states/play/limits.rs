//! What ends a connection in play from the client's side: silence, idling and
//! flooding.

use std::time::Instant;

use crate::edge::context::EdgeContext;
use crate::edge::error::EdgeError;
use crate::edge::io::Io;
use crate::edge::rate::PacketBudget;
use crate::edge::states::idle::Idle;
use crate::edge::states::travel;
use crate::model::{Meter, Travel};
use crate::protocol::generated::play::Serverbound;
use crate::protocol::generated::play::clientbound::{Disconnect, KeepAlive};
use crate::protocol::{TextComponent, marker};

/// Sends the next keep-alive, or ends a connection that stopped answering.
pub(super) async fn keep_alive(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    (start, heard): (Instant, Instant),
    (pending, meter): (&mut Option<(i64, Instant)>, &Meter),
) -> Result<(), EdgeError> {
    let after = ctx.settings.keep_alive_timeout;
    let silent = if heard.elapsed() >= after {
        // The client sends nothing at all: the read has no timer of its own.
        "a play packet"
    } else if let Some((_, sent)) = *pending {
        if sent.elapsed() < after {
            return Ok(());
        }
        "a keep-alive"
    } else {
        let id = i64::try_from(start.elapsed().as_millis()).unwrap_or(i64::MAX);
        io.send(&KeepAlive { id }).await?;
        *pending = Some((id, Instant::now()));
        meter.asked();
        return Ok(());
    };
    disconnect(io, "disconnect.timeout").await;
    Err(EdgeError::Timeout {
        waiting_for: silent,
        after,
    })
}

/// Disconnects a player who has done nothing for `player-idle-timeout`.
pub(super) async fn within_idle_limit(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    idle: &Idle,
) -> Result<(), EdgeError> {
    let minutes = ctx.settings.access.live().player_idle_timeout();
    if !idle.timed_out(minutes, Instant::now()) {
        return Ok(());
    }
    disconnect(io, "multiplayer.disconnect.idling").await;
    Err(EdgeError::Refused("idle for too long".into()))
}

/// Counts a packet: disconnects a client that sends them faster than its
/// budget, and notes what the player did.
pub(super) async fn within_budget(
    io: &mut Io<marker::Play>,
    (rate, idle): (&mut PacketBudget, &mut Idle),
    packet: &Serverbound,
    heard: Instant,
) -> Result<(), EdgeError> {
    idle.saw(packet, heard);
    if rate.take(Instant::now()) {
        return Ok(());
    }
    disconnect(io, "disconnect.spam").await;
    Err(EdgeError::Flood {
        per_second: rate.per_second(),
    })
}

/// Sends a translated disconnect reason and ends the stream.
pub(super) async fn disconnect(io: &mut Io<marker::Play>, key: &str) {
    let reason = TextComponent::from_nbt(crate::protocol::Nbt::Compound(
        crate::protocol::NbtCompound::default()
            .with("translate", crate::protocol::Nbt::String(key.into())),
    ));
    if let Ok(reason) = reason {
        let _ = io.send(&Disconnect { reason }).await;
    }
    io.shutdown().await;
}

/// Ends the connection of a player of an instance that stops: with a transfer
/// to the proxy that takes over, if there is one, and else with the reason.
pub(super) async fn part(io: &mut Io<marker::Play>, successor: Option<&(String, u16)>) {
    let Some((host, port)) = successor else {
        disconnect(io, "multiplayer.disconnect.server_shutdown").await;
        return;
    };
    let travel = Travel::Transfer {
        host: host.clone(),
        port: *port,
    };
    // A client that is gone already takes neither.
    let _ = travel::send(io, travel).await;
    io.shutdown().await;
}
