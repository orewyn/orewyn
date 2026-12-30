//! Showing a world to a client: the join packet, the arrival at a spawn
//! point and the respawn sequence of a world change
//! ([ADR-0032](../../../../docs/adr/ADR-0032-respawn-sequence-for-a-world-change.md)).

use crate::edge::states::position::position;
use crate::model::Steering;
use crate::model::{BlockPlace, Text, WorldInfo};
use crate::protocol::generated::play::clientbound::{
    CustomPayload, GameEvent, Login, MoveVehicle, Ping, PlayerPosition, PostEffects, Respawn,
    SetDefaultSpawnPosition, SystemChat, TabList,
};
use crate::protocol::generated::types::{
    GameType, GlobalPos, PlayerSpawnInfo, PositionMoveRotation, RespawnData, Vec3d,
};
use crate::protocol::{Identifier, PrefixedVec, RestBytes, VarInt, marker};

mod text;
pub(crate) use text::{component, node, translatable};

use super::dimension::dimension_type;
use crate::edge::context::{Auth, EdgeContext};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// Game event: the client may stop waiting for chunks around the player.
const LEVEL_CHUNKS_LOAD_START: u8 = 13;

pub(crate) fn setup(e: &impl ToString) -> EdgeError {
    EdgeError::Setup(e.to_string())
}

/// The block of a coordinate: rounded down, and kept inside the range of the position type.
#[allow(
    clippy::cast_possible_truncation,
    reason = "clamped to the i32 range first"
)]
fn block(v: f64) -> i32 {
    v.floor().clamp(-30_000_000.0, 30_000_000.0) as i32
}

pub(super) fn identifier(id: &str) -> Result<Identifier, EdgeError> {
    Identifier::new(id).map_err(|e| setup(&e))
}

pub(super) fn spawn_info(
    ctx: &EdgeContext,
    world: &WorldInfo,
    died: Option<&BlockPlace>,
) -> Result<PlayerSpawnInfo, EdgeError> {
    let (type_id, sea_level) = dimension_type(ctx, world)?;
    Ok(PlayerSpawnInfo {
        dimension_type: VarInt(type_id),
        dimension: identifier(&world.id)?,
        game_type: GameType::Spectator,
        previous_game_type: VarInt(0),
        is_flat: false,
        last_death_location: died.map(global_pos).transpose()?,
        portal_cooldown: VarInt(0),
        sea_level: VarInt(sea_level),
    })
}

fn global_pos(at: &BlockPlace) -> Result<GlobalPos, EdgeError> {
    Ok(GlobalPos {
        dimension: identifier(&at.dimension)?,
        pos: position(at.pos)?,
    })
}

/// The join packet. It lists every persistent world as a dimension name.
pub(crate) async fn join(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity_id: i32,
    first: &WorldInfo,
    died: Option<&BlockPlace>,
) -> Result<(), EdgeError> {
    let names = ctx
        .settings
        .worlds
        .worlds
        .iter()
        .map(|w| identifier(&w.id))
        .collect::<Result<Vec<_>, _>>()?;
    io.send(&Login {
        player_id: entity_id,
        // ponytail: the hearts follow the world of the join; a world change does not
        // resend them. Vanilla's flag is one for the whole server.
        hardcore: ctx.settings.worlds.hardcore.contains(&first.id),
        levels: PrefixedVec::new(names).map_err(|_| setup(&"levels"))?,
        max_players: VarInt(
            i32::try_from(ctx.settings.access.live().max_players()).unwrap_or(i32::MAX),
        ),
        chunk_radius: VarInt(i32::try_from(ctx.view_distance()).unwrap_or(2)),
        simulation_distance: VarInt(i32::try_from(ctx.simulation_distance()).unwrap_or(2)),
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        spawn: spawn_info(ctx, first, died)?,
        online_mode: matches!(ctx.auth, Auth::Online(_) | Auth::Forwarded(_)),
        enforces_secure_chat: ctx.enforces_secure_chat(),
    })
    .await
}

async fn load_start(io: &mut Io<marker::Play>) -> Result<(), EdgeError> {
    io.send(&GameEvent {
        event: LEVEL_CHUNKS_LOAD_START,
        param: 0.0,
    })
    .await
}

async fn default_spawn(io: &mut Io<marker::Play>, world: &WorldInfo) -> Result<(), EdgeError> {
    io.send(&SetDefaultSpawnPosition {
        respawn: RespawnData {
            pos: GlobalPos {
                dimension: identifier(&world.id)?,
                // ponytail: the block of the spawn point; no terrain reads it before 0.1.0.
                pos: position([world.spawn.0, world.spawn.1, world.spawn.2].map(block))?,
            },
            yaw: world.rotation[0],
            pitch: world.rotation[1],
        },
    })
    .await
}

/// Puts the player at a place, standing still, as the next teleport to confirm.
pub(crate) async fn teleport_to(
    io: &mut Io<marker::Play>,
    [x, y, z]: [f64; 3],
    [y_rot, x_rot]: [f32; 2],
    teleports: &mut i32,
) -> Result<(), EdgeError> {
    *teleports += 1;
    io.send(&PlayerPosition {
        id: VarInt(*teleports),
        change: PositionMoveRotation {
            position: Vec3d { x, y, z },
            delta_movement: Vec3d {
                x: 0.0,
                y: 0.0,
                z: 0.0,
            },
            y_rot,
            x_rot,
        },
        relatives: 0,
    })
    .await
}

/// After the join packet and the tab list entry: the client leaves the
/// loading screen.
pub(crate) async fn arrive(
    io: &mut Io<marker::Play>,
    world: &WorldInfo,
    teleports: &mut i32,
) -> Result<(), EdgeError> {
    load_start(io).await?;
    default_spawn(io, world).await?;
    teleport_to(io, world.spawn.into(), world.rotation, teleports).await
}

/// A world change: `respawn` with the new dimension name, the spawn point,
/// then level chunks load start.
pub(crate) async fn respawn(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    world: &WorldInfo,
    died: Option<&BlockPlace>,
    teleports: &mut i32,
) -> Result<(), EdgeError> {
    io.send(&Respawn {
        spawn: spawn_info(ctx, world, died)?,
        data_to_keep: 0,
    })
    .await?;
    // The order of a vanilla dimension change (ADR-0032): respawn, the player's
    // position, the spawn point, then level chunks load start.
    teleport_to(io, world.spawn.into(), world.rotation, teleports).await?;
    default_spawn(io, world).await?;
    load_start(io).await
}

/// Sets the tab list header and footer.
pub(crate) async fn tab_list(
    io: &mut Io<marker::Play>,
    header: &Text,
    footer: &Text,
) -> Result<(), EdgeError> {
    io.send(&TabList {
        header: component(header)?,
        footer: component(footer)?,
    })
    .await
}

/// A plugin message.
pub(crate) async fn payload(
    io: &mut Io<marker::Play>,
    channel: &str,
    data: Vec<u8>,
) -> Result<(), EdgeError> {
    io.send(&CustomPayload {
        channel: identifier(channel)?,
        data: RestBytes::new(data).map_err(|e| setup(&e))?,
    })
    .await
}

/// Every post effect on the client's screen. What is no ID, from a file or NBT, is left out.
pub(crate) async fn post_effects(
    io: &mut Io<marker::Play>,
    effects: &[String],
) -> Result<(), EdgeError> {
    let effects: Vec<_> = effects.iter().filter_map(|e| identifier(e).ok()).collect();
    let effects = PrefixedVec::new(effects).map_err(|e| setup(&e))?;
    io.send(&PostEffects { effects }).await
}

/// A system message, not chat.
pub(crate) async fn message(io: &mut Io<marker::Play>, text: &Text) -> Result<(), EdgeError> {
    io.send(&system_chat(text)?).await
}

/// The packet of a message in the chat.
pub(crate) fn system_chat(text: &Text) -> Result<SystemChat, EdgeError> {
    Ok(SystemChat {
        content: component(text)?,
        overlay: false,
    })
}

/// Sends a ping with this ID; the client answers with a pong.
pub(crate) async fn ping(io: &mut Io<marker::Play>, id: i32) -> Result<(), EdgeError> {
    io.send(&Ping { id }).await
}

/// Puts the client's vehicle where the instance has it.
pub(crate) async fn move_vehicle(io: &mut Io<marker::Play>, at: Steering) -> Result<(), EdgeError> {
    let [x, y, z] = at.position;
    io.send(&MoveVehicle {
        position: Vec3d { x, y, z },
        y_rot: at.yaw,
        x_rot: at.pitch,
    })
    .await
}
