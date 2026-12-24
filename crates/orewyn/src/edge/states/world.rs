//! Showing a world to a client: the join packet, the arrival at a spawn
//! point and the respawn sequence of a world change
//! ([ADR 0035](../../../../docs/adr/0035-respawn-sequence-for-a-world-change.md)).

use crate::model::{Text, WorldInfo};
use crate::protocol::generated::play::clientbound::{
    CustomPayload, GameEvent, Login, Ping, PlayerPosition, Respawn, SetDefaultSpawnPosition,
    SystemChat, TabList,
};
use crate::protocol::generated::types::{
    GameType, GlobalPos, PlayerSpawnInfo, PositionMoveRotation, RespawnData, Vec3d,
};
use crate::protocol::{
    Identifier, Nbt, NbtCompound, Position, PrefixedVec, RestBytes, TextComponent, VarInt, marker,
};

use super::dimension::dimension_type;
use crate::edge::context::{Auth, EdgeContext};
use crate::edge::error::EdgeError;
use crate::edge::io::Io;

/// Game event: the client may stop waiting for chunks around the player.
const LEVEL_CHUNKS_LOAD_START: u8 = 13;

fn setup(e: &impl ToString) -> EdgeError {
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

fn spawn_info(ctx: &EdgeContext, world: &WorldInfo) -> Result<PlayerSpawnInfo, EdgeError> {
    let (type_id, sea_level) = dimension_type(ctx, world)?;
    Ok(PlayerSpawnInfo {
        dimension_type: VarInt(type_id),
        dimension: identifier(&world.id)?,
        game_type: GameType::Spectator,
        previous_game_type: VarInt(0),
        is_flat: false,
        last_death_location: None,
        portal_cooldown: VarInt(0),
        sea_level: VarInt(sea_level),
    })
}

/// The join packet. It lists every persistent world as a dimension name.
pub(crate) async fn join(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    entity_id: i32,
    first: &WorldInfo,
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
        hardcore: false,
        levels: PrefixedVec::new(names).map_err(|_| setup(&"levels"))?,
        max_players: VarInt(i32::try_from(ctx.settings.max_players).unwrap_or(i32::MAX)),
        chunk_radius: VarInt(i32::try_from(ctx.settings.view_distance).unwrap_or(2)),
        simulation_distance: VarInt(i32::try_from(ctx.settings.simulation_distance).unwrap_or(2)),
        reduced_debug_info: false,
        show_death_screen: true,
        do_limited_crafting: false,
        spawn: spawn_info(ctx, first)?,
        online_mode: matches!(ctx.auth, Auth::Online(_) | Auth::Forwarded(_)),
        enforces_secure_chat: false,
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
                pos: Position::new(
                    block(world.spawn.0),
                    block(world.spawn.1),
                    block(world.spawn.2),
                )
                .map_err(|e| setup(&e))?,
            },
            yaw: 0.0,
            pitch: 0.0,
        },
    })
    .await
}

async fn position(
    io: &mut Io<marker::Play>,
    world: &WorldInfo,
    teleports: &mut i32,
) -> Result<(), EdgeError> {
    *teleports += 1;
    let (x, y, z) = world.spawn;
    io.send(&PlayerPosition {
        id: VarInt(*teleports),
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

/// After the join packet and the tab list entry: the client leaves the
/// loading screen.
pub(crate) async fn arrive(
    io: &mut Io<marker::Play>,
    world: &WorldInfo,
    teleports: &mut i32,
) -> Result<(), EdgeError> {
    load_start(io).await?;
    default_spawn(io, world).await?;
    position(io, world, teleports).await
}

/// A world change: `respawn` with the new dimension name, the spawn point,
/// then level chunks load start.
pub(crate) async fn respawn(
    io: &mut Io<marker::Play>,
    ctx: &EdgeContext,
    world: &WorldInfo,
    teleports: &mut i32,
) -> Result<(), EdgeError> {
    io.send(&Respawn {
        spawn: spawn_info(ctx, world)?,
        data_to_keep: 0,
    })
    .await?;
    // The order of a vanilla dimension change (ADR 0035): respawn, the player's
    // position, the spawn point, then level chunks load start.
    position(io, world, teleports).await?;
    default_spawn(io, world).await?;
    load_start(io).await
}

/// A system message.
/// A neutral text as a network text component: one span is a compound,
/// more are the `extra` list of an empty compound.
pub(crate) fn component(text: &Text) -> Result<TextComponent, EdgeError> {
    fn span(s: &crate::model::Span) -> Nbt {
        let mut c = NbtCompound::default().with("text", Nbt::String(s.text.clone()));
        if let Some(color) = &s.color {
            c.insert("color", Nbt::String(color.clone()));
        }
        for (name, bit) in [
            ("bold", crate::model::Style::BOLD),
            ("italic", crate::model::Style::ITALIC),
            ("underlined", crate::model::Style::UNDERLINED),
            ("strikethrough", crate::model::Style::STRIKETHROUGH),
            ("obfuscated", crate::model::Style::OBFUSCATED),
        ] {
            if s.style.has(bit) {
                c.insert(name, Nbt::Byte(1));
            }
        }
        if let Some(s) = &s.suggests {
            let action = |action: &str, key: &str, value: Nbt| {
                let c = NbtCompound::default().with("action", Nbt::String(action.to_owned()));
                Nbt::Compound(c.with(key, value))
            };
            let command = Nbt::String(s.command.clone());
            c.insert("click_event", action("suggest_command", "command", command));
            let hint = NbtCompound::default().with("translate", Nbt::String(s.hint.clone()));
            c.insert(
                "hover_event",
                action("show_text", "value", Nbt::Compound(hint)),
            );
        }
        Nbt::Compound(c)
    }
    let nbt = match text.spans.as_slice() {
        [one] => span(one),
        spans => {
            let list = crate::protocol::NbtList::new(spans.iter().map(span).collect())
                .map_err(|e| setup(&e))?;
            Nbt::Compound(
                NbtCompound::default()
                    .with("text", Nbt::String(String::new()))
                    .with("extra", Nbt::List(list)),
            )
        }
    };
    TextComponent::from_nbt(nbt).map_err(|e| setup(&e))
}

/// Sets the tab list header and footer that the join event resolved.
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

/// A system message, not chat.
pub(crate) async fn message(io: &mut Io<marker::Play>, text: &Text) -> Result<(), EdgeError> {
    io.send(&SystemChat {
        content: component(text)?,
        overlay: false,
    })
    .await
}

/// Sends a ping with this ID; the client answers with a pong.
pub(crate) async fn ping(io: &mut Io<marker::Play>, id: i32) -> Result<(), EdgeError> {
    io.send(&Ping { id }).await
}
