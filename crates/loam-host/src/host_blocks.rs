//! The host contracts `host:blocks/read` and `write`: blocks, biomes and heights of loaded
//! chunks. A call never loads a chunk; reads answer from the chunks as the phase began.

use loam_contracts::{ContractError, Handle, Value};
use loam_kernel::{Sender, Worlds};
use loam_world::HeightmapKind;

/// The answer for a position in a chunk that is not loaded.
const NONE: u32 = u32::MAX;
/// The answer for a column that has no height.
const NO_HEIGHT: i32 = i32::MIN;
/// The most positions in one call.
const MAX: usize = 65_536;

fn failed(e: impl Into<String>) -> ContractError {
    ContractError::Failed(e.into())
}

fn ints<const N: usize>(bytes: &[u8]) -> Result<Vec<[i32; N]>, ContractError> {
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
            for (v, b) in out.iter_mut().zip(c.chunks_exact(4)) {
                *v = i32::from_le_bytes([b[0], b[1], b[2], b[3]]);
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
        ("biomes", [Value::Bytes(b)]) => Ok(pack(
            worlds
                .biomes_at(&id, &ints::<3>(b)?)
                .into_iter()
                .map(|v| v.unwrap_or(NONE)),
        )),
        ("height", [Value::U8(k), Value::Bytes(b)]) => Ok(Value::Bytes(
            worlds
                .heights_at(&id, kind(*k)?, &ints::<2>(b)?)
                .into_iter()
                .flat_map(|v| v.unwrap_or(NO_HEIGHT).to_le_bytes())
                .collect(),
        )),
        (f, _) => Err(ContractError::BadCall(format!(
            "{f}: the arguments do not match the contract"
        ))),
    }
}

/// Answers `host:blocks/write.set`.
pub(crate) fn write(
    worlds: &Worlds,
    by: &Sender<'_>,
    world: Handle,
    bytes: &[u8],
    updates: bool,
) -> Result<Value, ContractError> {
    let blocks = ints::<4>(bytes)?
        .into_iter()
        .map(|[x, y, z, state]| ([x, y, z], state.cast_unsigned()))
        .collect();
    worlds
        .set_blocks(by, world, blocks, updates)
        .map(|()| Value::Unit)
        .map_err(failed)
}
