//! The play state: an empty void world and keep-alives.

use std::time::Instant;

use loam_model::{Acted, ClientAction, ClientChange, ClientInfo, Movement, PlayerCommand};

use crate::rate::PacketBudget;
use crate::states::client_info;
use crate::states::control::Control;
use crate::states::interact;
use loam_protocol::generated::play::Serverbound;
use loam_protocol::generated::play::clientbound::{
    BlockChangedAck, Disconnect, KeepAlive, PlayerInfoUpdate,
};
use loam_protocol::generated::types::{GameType, MoveFlags, PlayerInfoAdd, PlayerInfoEntry};
use loam_protocol::{Masked, MaskedVec, TextComponent, marker};
use tokio::sync::mpsc;

use loam_auth::session::Profile;

use crate::context::EdgeContext;
use crate::error::EdgeError;
use crate::io::Io;
use crate::states::world;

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
) -> Result<(), EdgeError> {
    let End {
        mut commands,
        replaced,
    } = end;
    let _online = ctx.join();
    let mut control = Control::default();
    let Some(first) = ctx.settings.worlds.default_world() else {
        return Err(EdgeError::Setup(
            "the default world is not configured".into(),
        ));
    };
    world::join(&mut io, ctx, profile, first).await?;
    show_in_tab_list(&mut io, profile).await?;
    world::arrive(&mut io, first, &mut control.teleports).await?;
    let s = &ctx.settings;
    let mut ticker = tokio::time::interval(s.keep_alive_interval);
    let mut pending: Option<(i64, Instant)> = None;
    let mut chunk_tick = tokio::time::interval(std::time::Duration::from_millis(50));
    let start = Instant::now();
    let mut budget = PacketBudget::new(s.max_packets_per_second, start);
    loop {
        tokio::select! {
            () = ctx.shutdown.cancelled() => {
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
            _ = chunk_tick.tick() => control.pump(&mut io, ctx).await?,
            _ = ticker.tick() => {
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
            packet = io.recv(s.keep_alive_timeout, "a play packet", Serverbound::decode) => {
                let packet = packet?;
                if !budget.take(Instant::now()) {
                    disconnect(&mut io, "disconnect.spam").await;
                    return Err(EdgeError::Flood { per_second: s.max_packets_per_second });
                }
                // The answer makes the client drop the block change it predicted:
                // no client changes a block yet.
                if let Some(sequence) = interact::sequence(&packet) {
                    io.send(&BlockChangedAck { sequence }).await?;
                }
                // A click on a menu needs an answer at once too: it is undone.
                if let Serverbound::ContainerClick(c) = &packet
                    && let Some(click) = control.menu.clicked(&mut io, c).await?
                {
                    acted(ctx, profile, ClientAction::MenuClick(click));
                }
                incoming(ctx, profile, &mut control, &mut info, &mut pending, packet);
            }
        }
    }
}

/// Handles one packet from the client.
fn incoming(
    ctx: &EdgeContext,
    profile: &Profile,
    control: &mut Control,
    info: &mut ClientInfo,
    pending: &mut Option<(i64, Instant)>,
    packet: Serverbound,
) {
    let me = profile.id;
    match packet {
        Serverbound::KeepAlive(k) => {
            if let Some((id, sent)) = *pending
                && id == k.id
            {
                *pending = None;
                let ms = u32::try_from(sent.elapsed().as_millis()).unwrap_or(u32::MAX);
                ctx.link.client(me, ClientChange::Latency(ms));
            }
        }
        Serverbound::AcceptTeleportation(t) => {
            if let Some(n) = control.confirmed(t.id.0) {
                acted(ctx, profile, ClientAction::Confirmed(n));
            }
        }
        Serverbound::ContainerClose(c) => {
            if let Some(menu) = control.menu.closed(c.container.0) {
                acted(ctx, profile, ClientAction::MenuClosed(menu));
            }
        }
        Serverbound::ChunkBatchReceived(b) => control.batch_received(b.chunks_per_tick),
        Serverbound::Pong(p) => acted(ctx, profile, ClientAction::Pong(p.id)),
        Serverbound::MovePlayerPos(_)
        | Serverbound::MovePlayerPosRot(_)
        | Serverbound::MovePlayerRot(_)
        | Serverbound::MovePlayerStatusOnly(_)
            if !control.takes_moves() => {}
        Serverbound::MovePlayerPos(p) => {
            moved(ctx, profile, Some([p.x, p.y, p.z]), None, &p.flags);
        }
        Serverbound::MovePlayerPosRot(p) => moved(
            ctx,
            profile,
            Some([p.x, p.y, p.z]),
            Some([p.y_rot, p.x_rot]),
            &p.flags,
        ),
        Serverbound::MovePlayerRot(p) => {
            moved(ctx, profile, None, Some([p.y_rot, p.x_rot]), &p.flags);
        }
        Serverbound::MovePlayerStatusOnly(p) => moved(ctx, profile, None, None, &p.flags),
        Serverbound::ClientInformation(c) => {
            // Only a change goes to the kernel: the same settings again cost nothing.
            let before = info.clone();
            client_info::options(info, &c.information);
            if *info != before {
                ctx.link.client(me, ClientChange::Info(info.clone()));
            }
        }
        Serverbound::PlayerAbilities(a) => {
            ctx.link.client(me, ClientChange::Flying(a.flags & 2 != 0));
        }
        p => {
            if let Some(action) = interact::action(&p) {
                acted(ctx, profile, action);
            } else {
                tracing::trace!(packet = p.name(), "play packet");
            }
        }
    }
}

/// Tells the kernel where the client says it is. `ponytail:` the position is
/// trusted; movement validation is 0.2.0 ([ADR 0070](../../../../docs/adr/0070-positions-without-validation.md)).
/// A plugin can cancel a move ([ADR 0132](../../../../docs/adr/0132-client-events.md)).
fn moved(
    ctx: &EdgeContext,
    profile: &Profile,
    position: Option<[f64; 3]>,
    rotation: Option<[f32; 2]>,
    flags: &MoveFlags,
) {
    let movement = Movement {
        position,
        rotation,
        on_ground: flags.on_ground,
        horizontal_collision: flags.horizontal_collision,
    };
    acted(ctx, profile, ClientAction::Move(movement));
}

/// Queues what the client did, in packet order.
fn acted(ctx: &EdgeContext, profile: &Profile, action: ClientAction) {
    if let Some(a) = Acted::new(profile.id, action) {
        ctx.link.acted(a);
    }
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
    let reason = TextComponent::from_nbt(loam_protocol::Nbt::Compound(
        loam_protocol::NbtCompound::default()
            .with("translate", loam_protocol::Nbt::String(key.into())),
    ));
    if let Ok(reason) = reason {
        let _ = io.send(&Disconnect { reason }).await;
    }
    io.shutdown().await;
}
