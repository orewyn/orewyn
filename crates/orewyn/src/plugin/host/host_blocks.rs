//! The host contracts `host:blocks/read` and `write`: blocks, biomes, heights, light and block
//! entities. A read never loads a chunk: it answers from the loaded and the fetched chunks as
//! the phase began.

use crate::kernel::{BoxMove, Sender, Worlds};
use crate::plugin::contracts::{ContractError, Handle, Value};
use crate::plugin::host::host_api::{bad, failed};
use crate::plugin::host::host_worlds::done;
use orewyn_shared::world::HeightmapKind;

pub(crate) mod points;
mod rain;
mod ticks;

/// The answer for a position in a chunk that is not loaded.
const NONE: u32 = u32::MAX;
/// The answer for a light level that is not known.
const NO_LIGHT: u8 = u8::MAX;
/// The answer for a column that has no height.
const NO_HEIGHT: i32 = i32::MIN;
/// The most positions in one call.
const MAX: usize = 65_536;

/// The questions about one block state.
pub(crate) fn of_state(worlds: &Worlds, f: &str, id: u32) -> Result<Value, ContractError> {
    let answer = match f {
        "state-name" => worlds.state_name(id),
        _ => worlds.block_entity_of(id),
    };
    answer.map(Value::Str).map_err(failed)
}

pub(crate) fn ints<const N: usize>(bytes: &[u8]) -> Result<Vec<[i32; N]>, ContractError> {
    let size = N * 4;
    if !bytes.len().is_multiple_of(size) {
        return Err(failed(format!("positions are {size} bytes each")));
    }
    if bytes.len() / size > MAX {
        return Err(failed(format!("at most {MAX} positions in one call")));
    }
    Ok(bytes
        .chunks_exact(size)
        .map(|c| {
            let mut out = [0i32; N];
            for (v, b) in out.iter_mut().zip(c.as_chunks::<4>().0) {
                *v = i32::from_le_bytes(*b);
            }
            out
        })
        .collect())
}

fn pack(values: impl Iterator<Item = u32>) -> Value {
    Value::Bytes(values.flat_map(u32::to_le_bytes).collect())
}

fn kind(n: u8) -> Result<HeightmapKind, ContractError> {
    match n {
        1 => Ok(HeightmapKind::WorldSurface),
        3 => Ok(HeightmapKind::OceanFloor),
        4 => Ok(HeightmapKind::MotionBlocking),
        5 => Ok(HeightmapKind::MotionBlockingNoLeaves),
        _ => Err(failed(format!("no heightmap kind {n}; use 1, 3, 4 or 5"))),
    }
}

/// One box of `collide`: six `f64`, three `f32` and a `u32`.
fn box_move(bytes: &[u8; 64]) -> BoxMove {
    let (longs, _) = bytes.as_chunks::<8>();
    let (words, _) = bytes.as_chunks::<4>();
    let long = |i: usize| f64::from_le_bytes(longs.get(i).copied().unwrap_or_default());
    let word = |i: usize| words.get(i).copied().unwrap_or_default();
    let short = |i: usize| f32::from_le_bytes(word(i));
    BoxMove {
        feet: [long(0), long(1), long(2)],
        motion: [long(3), long(4), long(5)],
        width: short(12),
        height: short(13),
        step: short(14),
        on_ground: u32::from_le_bytes(word(15)) == 1,
    }
}

fn collide(worlds: &Worlds, world: &str, bytes: &[u8]) -> Result<Value, ContractError> {
    let (moves, []) = bytes.as_chunks::<64>() else {
        return Err(failed("a move is 64 bytes"));
    };
    if moves.len() > MAX {
        return Err(failed(format!("at most {MAX} moves in one call")));
    }
    let moves: Vec<BoxMove> = moves.iter().map(box_move).collect();
    let left = worlds.collide(world, &moves).map_err(failed)?;
    Ok(Value::Bytes(
        left.into_iter()
            .flatten()
            .flat_map(f64::to_le_bytes)
            .collect(),
    ))
}

/// Answers one call of `host:blocks/read`.
pub(crate) fn call(
    worlds: &Worlds,
    function: &str,
    world: Handle,
    rest: &[Value],
) -> Result<Value, ContractError> {
    let (id, _) = worlds
        .row_of(world)
        .ok_or_else(|| failed("not a live world handle"))?;
    match (function, rest) {
        ("blocks", [Value::Bytes(b)]) => Ok(pack(
            worlds
                .blocks_at(&id, &ints::<3>(b)?)
                .into_iter()
                .map(|v| v.unwrap_or(NONE)),
        )),
        (
            "section",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::U64(known),
            ],
        ) => Ok(Value::Bytes(worlds.section_at(&id, [*x, *y, *z], *known))),
        ("biomes", [Value::Bytes(b)]) => Ok(pack(
            worlds
                .biomes_at(&id, &ints::<3>(b)?)
                .into_iter()
                .map(|v| v.unwrap_or(NONE)),
        )),
        ("collide", [Value::Bytes(b)]) => collide(worlds, &id, b),
        ("light", [Value::Bytes(b)]) => Ok(Value::Bytes(
            worlds
                .light_at(&id, &ints::<3>(b)?)
                .into_iter()
                .flatten()
                .map(|v| v.unwrap_or(NO_LIGHT))
                .collect(),
        )),
        ("has-collision", [Value::U32(state)]) => worlds
            .has_collision(&id, *state)
            .map(Value::Bool)
            .map_err(failed),
        ("rain", [Value::Bytes(b)]) => rain::answer(worlds, world, &id, &ints::<3>(b)?),
        ("block-entities", [Value::Bytes(b)]) => worlds
            .block_entities_in(&id, &ints::<2>(b)?)
            .map(Value::Bytes)
            .map_err(failed),
        ("ticks", [Value::Bytes(b)]) => worlds
            .ticks_in(&id, &ints::<2>(b)?)
            .map(Value::Bytes)
            .map_err(failed),
        ("height", [Value::U8(k), Value::Bytes(b)]) => Ok(Value::Bytes(
            worlds
                .heights_at(&id, kind(*k)?, &ints::<2>(b)?)
                .into_iter()
                .flat_map(|v| v.unwrap_or(NO_HEIGHT).to_le_bytes())
                .collect(),
        )),
        (f, _) => Err(bad(f)),
    }
}

/// Answers `host:blocks/read.fetch` and `find-points`, which reply in the next tick.
pub(crate) fn ask(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    world: Handle,
    args: &[Value],
) -> Result<Value, ContractError> {
    let ticket = match (function, args) {
        ("fetch", [Value::Bytes(columns)]) => worlds.fetch(by, world, ints::<2>(columns)?),
        (
            "find-points",
            [
                Value::S32(x),
                Value::S32(y),
                Value::S32(z),
                Value::U32(radius),
                Value::Str(kind),
            ],
        ) => worlds.find_points(by, world, [*x, *y, *z], *radius, kind),
        _ => return Err(failed(format!("wrong arguments for `{function}`"))),
    };
    ticket.map(Value::U64).map_err(failed)
}

/// The blocks of a write: a position and a state ID in 16 bytes each.
pub(crate) fn blocks(bytes: &[u8]) -> Result<Vec<([i32; 3], u32)>, ContractError> {
    Ok(ints::<4>(bytes)?
        .into_iter()
        .map(|[x, y, z, state]| ([x, y, z], state.cast_unsigned()))
        .collect())
}

/// A block entity's position and NBT.
type Entity = ([i32; 3], Vec<u8>);

/// Block entities as `host:blocks` packs them: x, y, z, the length, then the NBT.
fn entities(mut bytes: &[u8]) -> Result<Vec<Entity>, ContractError> {
    let mut out = Vec::new();
    while !bytes.is_empty() {
        let bad = || failed("a block entity is x, y, z, the length of its NBT and the NBT");
        let (head, rest) = bytes.split_first_chunk::<16>().ok_or_else(bad)?;
        let (words, _) = head.as_chunks::<4>();
        let word = |i: usize| words.get(i).copied().unwrap_or_default();
        let len = usize::try_from(u32::from_le_bytes(word(3))).map_err(|_| bad())?;
        let (nbt, rest) = rest.split_at_checked(len).ok_or_else(bad)?;
        let at = [0, 1, 2].map(|i| i32::from_le_bytes(word(i)));
        out.push((at, nbt.to_vec()));
        bytes = rest;
    }
    Ok(out)
}

/// Answers `host:blocks/write.set-biomes`, `set-block-entities` and `schedule-ticks`. A biome is
/// packed as `set` packs a block, with the biome ID in the place of the state.
pub(crate) fn write_bytes(
    worlds: &Worlds,
    by: &Sender<'_>,
    function: &str,
    world: Handle,
    bytes: &[u8],
) -> Result<Value, ContractError> {
    let asked = match function {
        "set-biomes" => worlds.set_biomes(by, world, blocks(bytes)?),
        "set-block-entities" => worlds.set_block_entities(by, world, entities(bytes)?),
        "schedule-ticks" => worlds.schedule_ticks(by, world, ticks::unpack(bytes)?),
        _ => Err(format!("no function `{function}`")),
    };
    asked.map(|()| Value::Unit).map_err(failed)
}

/// Answers `host:blocks/write.set`.
pub(crate) fn write(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    bytes: &[u8],
    updates: bool,
) -> Result<Value, ContractError> {
    let blocks = blocks(bytes)?;
    done(worlds.set_blocks(by, world, blocks, updates))
}
