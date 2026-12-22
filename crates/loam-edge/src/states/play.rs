//! The play state: an empty void world and keep-alives.

use std::time::Instant;

use loam_model::{Acted, ClientAction, ClientChange, ClientInfo, Movement, PlayerCommand};

use crate::states::budget;
use crate::states::chat::{ChatGate, Screened};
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

/// Puts the player in the world and keeps the connection alive until the
/// client leaves, stops answering, or the instance shuts down.
pub(crate) async fn run(
    mut io: Io<marker::Play>,
    ctx: &EdgeContext,
    profile: &Profile,
    mut commands: mpsc::Receiver<PlayerCommand>,
    mut info: ClientInfo,
    entity_id: i32,
) -> Result<(), EdgeError> {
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
    let mut ticker = tokio::time::interval(s.keep_alive_interval);
    let mut pending: Option<(i64, Instant)> = None;
    let mut chunk_tick = tokio::time::interval(std::time::Duration::from_millis(50));
    // The interval only runs while chunks wait: ticks missed meanwhile are not made up for.
    chunk_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Delay);
    // One registration for the whole connection: each new one takes the lock that every
    // connection shares.
    let shutdown = ctx.shutdown.cancelled();
    tokio::pin!(shutdown);
    let start = Instant::now();
    loop {
        tokio::select! {
            () = &mut shutdown => {
                disconnect(&mut io, "multiplayer.disconnect.server_shutdown").await;
                return Err(EdgeError::Shutdown);
            }
            command = commands.recv() => if let Some(c) = command {
                control.run(&mut io, ctx, profile.id, c).await?;
            },
            _ = chunk_tick.tick(), if control.chunks.is_due() => control.chunks.pump(&mut io, ctx).await?,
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
            packet = io.recv(s.keep_alive_timeout, "a play packet", budget::decode) => {
                let packet = packet?;
                // Using an item in the air changes no block: acknowledge it here.
                if let Some(sequence) = interact::sequence(&packet) {
                    io.send(&BlockChangedAck { sequence }).await?;
                }
                // A click on a menu needs an answer at once too: it is undone.
                match gate.screen(&packet, ctx.settings.access.level(profile.id) > 0) {
                    Some(Screened::Kick(key)) => {
                        disconnect(&mut io, key).await;
                        return Err(EdgeError::Refused(key.to_owned()));
                    }
                    Some(Screened::Act(action)) => acted(ctx, profile, action),
                    None => {}
                }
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
        Serverbound::ChunkBatchReceived(b) => control.chunks.acked(b.chunks_per_tick),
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
            client_info::options(info, &c.information);
            ctx.link.client(me, ClientChange::Info(info.clone()));
        }
        Serverbound::PlayerAbilities(a) => {
            ctx.link.client(me, ClientChange::Flying(a.flags & 2 != 0));
        }
        Serverbound::PlayerInput(i) => {
            ctx.link.client(me, ClientChange::Sneaking(i.input.shift));
        }
        Serverbound::PlayerCommand(c) => {
            if let Some(change) = client_info::command(c.action) {
                ctx.link.client(me, change);
            }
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

/// Tells the kernel where the client says it is. The kernel checks it in worlds
/// with physics ([ADR 0199](../../../../docs/adr/0199-movement-validation-behind-the-movement-event.md)).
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
