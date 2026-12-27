//! A world that the plugin paints: a `orewyn:world-gen/api` generator that fills
//! each chunk it is asked for. What it does not paint is void.
//!
//! The plugin provides the contract and hands each function on:
//!
//! ```rust,ignore
//! #[orewyn::provides("orewyn:world-gen/api@0.2")]
//! impl Arena {
//!     fn statuses(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
//!         Ok(orewyn::baked::statuses())
//!     }
//!
//!     fn generate(&mut self, _world: WorldHandle, _about: Vec<u8>, chunk: Vec<u8>, status: u8,
//!         _neighbours: Vec<u8>) -> Result<Vec<u8>, String> {
//!         orewyn::baked::generate(&chunk, status, |chunk, state| self.paint(chunk, state))
//!     }
//!
//!     fn dimension_types(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<String, String> {
//!         Ok(orewyn::baked::DIMENSION_TYPES.into())
//!     }
//!
//!     fn spawn(&mut self, _world: WorldHandle, _about: Vec<u8>) -> Result<Vec<u8>, String> {
//!         Ok(orewyn::baked::spawn([0, 64, 0]))
//!     }
//! }
//! ```

#[cfg(orewyn_worlds)]
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::BlockPos;
#[cfg(orewyn_worlds)]
use orewyn_shared::world::Chunk;
use orewyn_shared::world::codec::encode_spawn;
#[cfg(orewyn_worlds)]
use orewyn_shared::world::codec::{decode_chunk, encode_chunk};
use orewyn_shared::world::{Status, StatusPlan};

/// The dimension types of a baked world, as `dimension_types` answers them.
pub const DIMENSION_TYPES: &str = "minecraft:overworld";

/// The generator's plan: one step from an empty chunk to `features`.
#[must_use]
pub fn statuses() -> Vec<u8> {
    StatusPlan::single(Status::Features).encode()
}

/// The answer of `spawn`: players appear at this block.
#[must_use]
pub fn spawn(at: impl Into<BlockPos>) -> Vec<u8> {
    let BlockPos { x, y, z } = at.into();
    encode_spawn(Some((x, y, z)))
}

/// The answer of `generate`: the chunk of `bytes`, painted by `paint`, at `status`.
/// `paint` sets blocks and heightmaps, and looks up the ID of a block state name such as
/// `minecraft:oak_log[axis=y]` with its second argument. The plugin needs the permission
/// `host:blocks/read`.
///
/// # Errors
/// When the chunk or the status cannot be read, and the error of `paint`.
#[cfg(orewyn_worlds)]
pub fn generate(
    bytes: &[u8],
    status: u8,
    paint: impl FnOnce(&mut Chunk, fn(&str) -> Result<u32, String>) -> Result<(), String>,
) -> Result<Vec<u8>, String> {
    let status = Status::from_u8(status).ok_or("unknown status")?;
    let mut chunk = decode_chunk(bytes).map_err(|e| e.to_string())?;
    paint(&mut chunk, crate::world::host::blocks::read::state_id)?;
    chunk.status = status;
    Ok(encode_chunk(&chunk))
}
