//! The play state: an empty void world and keep-alives.

use std::time::Instant;

use loam_protocol::generated::play::Serverbound;
use loam_protocol::generated::play::clientbound::{
    Disconnect, GameEvent, KeepAlive, Login, PlayerPosition, SetDefaultSpawnPosition,
};
use loam_protocol::generated::types::{
    GameType, GlobalPos, PlayerSpawnInfo, PositionMoveRotation, RespawnData, Vec3d,
};
use loam_protocol::{
    DecodeErrorKind, Identifier, Position, PrefixedVec, TextComponent, VarInt, marker,
};

use crate::context::{Auth, EdgeContext};
use crate::error::EdgeError;
use crate::io::Io;

/// Game event: the client may stop waiting for chunks around the player.
const LEVEL_CHUNKS_LOAD_START: u8 = 13;
/// Where the player spawns: in the void, in spectator mode, so the client
/// shows the world without any chunks.
const SPAWN: (f64, f64, f64) = (0.5, 64.0, 0.5);
const VIEW_DISTANCE: i32 = 2;

/// Puts the player in the world and keeps the connection alive until the
/// client leaves, stops answering, or the instance shuts down.
pub(crate) async fn run(mut io: Io<marker::Play>, ctx: &EdgeContext) -> Result<(), EdgeError> {
    let _online = ctx.join();
    join_world(&mut io, ctx).await?;
    let s = &ctx.settings;
    let mut ticker = tokio::time::interval(s.keep_alive_interval);
    let mut pending: Option<(i64, Instant)> = None;
    let start = Instant::now();
    loop {
        tokio::select! {
            () = ctx.shutdown.cancelled() => {
                disconnect(&mut io, "multiplayer.disconnect.server_shutdown").await;
                return Err(EdgeError::Shutdown);
            }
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
                match packet {
                    Ok(Serverbound::KeepAlive(k)) if pending.is_some_and(|(id, _)| id == k.id) => pending = None,
                    Ok(p) => tracing::trace!(packet = p.name(), "play packet"),
                    // ponytail: the play schema is incomplete, so packets it does
                    // not list yet are skipped; make this an error once it is full.
                    Err(EdgeError::Decode(e)) if matches!(e.kind(), DecodeErrorKind::UnknownPacket { .. }) => {}
                    Err(e) => return Err(e),
                }
            }
        }
    }
}

async fn join_world(io: &mut Io<marker::Play>, ctx: &EdgeContext) -> Result<(), EdgeError> {
    let overworld =
        Identifier::minecraft("overworld").map_err(|e| EdgeError::Setup(e.to_string()))?;
    io.send(&Login {
        player_id: ctx.entity_id(),
        hardcore: false,
        levels: PrefixedVec::new(vec![overworld.clone()])
            .map_err(|_| EdgeError::Setup("levels".into()))?,
        max_players: VarInt(i32::try_from(ctx.settings.max_players).unwrap_or(i32::MAX)),
        chunk_radius: VarInt(VIEW_DISTANCE),
        simulation_distance: VarInt(VIEW_DISTANCE),
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        spawn: PlayerSpawnInfo {
            dimension_type: VarInt(ctx.sync.overworld_type),
            dimension: overworld.clone(),
            game_type: GameType::Spectator,
            previous_game_type: VarInt(0),
            is_flat: false,
            last_death_location: None,
            portal_cooldown: VarInt(0),
            sea_level: VarInt(63),
        },
        online_mode: matches!(ctx.auth, Auth::Online(_)),
        enforces_secure_chat: false,
    })
    .await?;
    io.send(&GameEvent {
        event: LEVEL_CHUNKS_LOAD_START,
        param: 0.0,
    })
    .await?;
    let (x, y, z) = SPAWN;
    io.send(&SetDefaultSpawnPosition {
        respawn: RespawnData {
            pos: GlobalPos {
                dimension: overworld,
                pos: Position::new(0, 64, 0).map_err(|e| EdgeError::Setup(e.to_string()))?,
            },
            yaw: 0.0,
            pitch: 0.0,
        },
    })
    .await?;
    io.send(&PlayerPosition {
        id: VarInt(1),
        change: PositionMoveRotation {
            position: Vec3d { x, y, z },
            delta_movement: Vec3d {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            y_rot: 0.0,
            x_rot: 0.0,
        },
        relatives: 0,
    })
    .await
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
