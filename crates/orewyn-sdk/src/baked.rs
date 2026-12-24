//! A world that is baked into the plugin: a [`Blueprint`] that a
//! `orewyn:world-gen/api` generator stamps into each chunk it is asked for.
//! Everything outside the blueprint is void.
//!
//! The plugin provides the contract and hands each function on:
//!
//! ```rust,ignore
//! #[orewyn::provides("orewyn:world-gen/api@0.1")]
//! impl Arena {
//!     fn statuses(&mut self, _world: WorldHandle) -> Result<Vec<u8>, String> {
//!         Ok(orewyn::baked::statuses())
//!     }
//!
//!     fn generate(&mut self, _world: WorldHandle, _seed: i64, chunk: Vec<u8>, status: u8,
//!         _neighbours: Vec<u8>) -> Result<Vec<u8>, String> {
//!         orewyn::baked::generate(&self.blueprint, &chunk, status)
//!     }
//!
//!     fn dimension_types(&mut self, _world: WorldHandle) -> Result<String, String> {
//!         Ok(orewyn::baked::DIMENSION_TYPES.into())
//!     }
//!
//!     fn spawn(&mut self, _world: WorldHandle, _seed: i64) -> Result<Vec<u8>, String> {
//!         Ok(orewyn::baked::spawn([0, 64, 0]))
//!     }
//! }
//! ```

use alloc::string::String;
#[cfg(orewyn_worlds)]
use alloc::string::ToString;
use alloc::vec::Vec;

use orewyn_shared::world::codec::encode_spawn;
#[cfg(orewyn_worlds)]
use orewyn_shared::world::codec::{decode_chunk, encode_chunk};
use orewyn_shared::world::{Chunk, HeightmapKind, Status, StatusPlan};
use satchel::blueprint::{Blueprint, Paint};

/// The dimension types of a baked world, as `dimension_types` answers them.
pub const DIMENSION_TYPES: &str = "minecraft:overworld";

/// The generator's plan: one step from an empty chunk to `features`.
#[must_use]
pub fn statuses() -> Vec<u8> {
    StatusPlan::single(Status::Features).encode()
}

/// The answer of `spawn`: players appear at this block.
#[must_use]
pub fn spawn([x, y, z]: [i32; 3]) -> Vec<u8> {
    encode_spawn(Some((x, y, z)))
}

/// Paints the part of `blueprint` that lies in `chunk` and sets its
/// heightmaps. `state` gives the ID of a block state name and is asked once
/// for each name. A name with properties, such as
/// `minecraft:oak_log[axis=y]`, has to give all of them.
///
/// # Errors
/// The error of `state` for a name that it does not know.
pub fn stamp(
    blueprint: &Blueprint,
    chunk: &mut Chunk,
    mut state: impl FnMut(&str) -> Result<u32, String>,
) -> Result<(), String> {
    let air = state("minecraft:air")?;
    let states = resolve(blueprint, &mut state)?;
    let mut tops = [None::<i32>; 256];
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    for paint in blueprint.paints() {
        let Some((xs, zs)) = overlap(paint, x0, z0) else {
            continue;
        };
        let Some(&(_, id)) = states.iter().find(|(name, _)| *name == paint.block) else {
            continue;
        };
        for x in xs.0..=xs.1 {
            for z in zs.0..=zs.1 {
                for y in paint.min.y..=paint.max.y {
                    chunk.set_block(x, y, z, id);
                }
                if let Some(top) = column(x - x0, z - z0).and_then(|i| tops.get_mut(i)) {
                    *top = (*top).max(Some(paint.max.y));
                }
            }
        }
    }
    set_heightmaps(chunk, &tops, air);
    Ok(())
}

/// The ID of every block that the blueprint names. All of them are looked up
/// for every chunk, so a name that does not exist fails the whole world at
/// once, not only the chunks that would show it.
fn resolve(
    blueprint: &Blueprint,
    mut state: impl FnMut(&str) -> Result<u32, String>,
) -> Result<Vec<(&'static str, u32)>, String> {
    let mut known: Vec<(&str, u32)> = Vec::new();
    for paint in blueprint.paints() {
        if !known.iter().any(|(name, _)| *name == paint.block) {
            known.push((paint.block, state(paint.block)?));
        }
    }
    Ok(known)
}

/// The x and z ranges of `paint` inside the chunk that starts at `x0`, `z0`.
fn overlap(paint: &Paint, x0: i32, z0: i32) -> Option<((i32, i32), (i32, i32))> {
    let xs = (paint.min.x.max(x0), paint.max.x.min(x0 + 15));
    let zs = (paint.min.z.max(z0), paint.max.z.min(z0 + 15));
    (xs.0 <= xs.1 && zs.0 <= zs.1).then_some((xs, zs))
}

fn column(x: i32, z: i32) -> Option<usize> {
    usize::try_from(z * 16 + x).ok()
}

/// Heightmaps hold the height of the top block above the world's bottom, plus
/// one. `tops` is the highest painted y of each column, which may be air.
// ponytail: all four maps count every block that is not air. Upgrade path: skip
// blocks that do not block motion when a baked world has grass or water on top.
fn set_heightmaps(chunk: &mut Chunk, tops: &[Option<i32>; 256], air: u32) {
    let bottom = chunk.dimension.min_y;
    let (x0, z0) = (chunk.pos.x * 16, chunk.pos.z * 16);
    let mut heights = [0_u16; 256];
    for ((height, top), i) in heights.iter_mut().zip(tops).zip(0_i32..) {
        let Some(top) = *top else {
            continue;
        };
        let solid = (bottom..=top).rev().find(|&y| {
            chunk
                .block(x0 + i % 16, y, z0 + i / 16)
                .is_some_and(|b| b != air)
        });
        *height = solid.map_or(0, |y| u16::try_from(y - bottom + 1).unwrap_or(0));
    }
    for kind in [
        HeightmapKind::WorldSurface,
        HeightmapKind::OceanFloor,
        HeightmapKind::MotionBlocking,
        HeightmapKind::MotionBlockingNoLeaves,
    ] {
        chunk.heightmaps.set_map(kind, heights);
    }
}

/// The answer of `generate`: the chunk of `bytes` with the blueprint stamped
/// into it, at `status`. The plugin needs the permission `host:blocks/read`.
///
/// # Errors
/// When the chunk or the status cannot be read or the blueprint names a block
/// state that does not exist.
#[cfg(orewyn_worlds)]
pub fn generate(blueprint: &Blueprint, bytes: &[u8], status: u8) -> Result<Vec<u8>, String> {
    let status = Status::from_u8(status).ok_or("unknown status")?;
    let mut chunk = decode_chunk(bytes).map_err(|e| e.to_string())?;
    stamp(
        blueprint,
        &mut chunk,
        crate::world::host::blocks::read::state_id,
    )?;
    chunk.status = status;
    Ok(encode_chunk(&chunk))
}

#[cfg(test)]
mod tests;
