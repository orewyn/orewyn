//! The chunks of an older version in a world's storage (`host:old-chunks/read`), for a world
//! generator that blends new terrain with them. Needs the permission `host:old-chunks/read`
//! and a world-aware plugin world.
//!
//! ```
//! use orewyn::old_chunks;
//! use orewyn::prelude::*;
//! use orewyn::world::host::types::handles::WorldHandle;
//!
//! fn old_floor(world: WorldHandle, x: i32, z: i32) -> Result<Option<i32>, Error> {
//!     Ok(old_chunks::old(world, x, z)?.map(|old| old.min_section * 16))
//! }
//! # let _ = old_floor;
//! ```

use orewyn_shared::world::codec::decode_old_chunk;
use orewyn_shared::world::provider::OldChunk;

use crate::error::Error;
use crate::world::host::old_chunks::read;
use crate::world::host::types::handles::WorldHandle;

/// The stored chunk at the chunk coordinates `x`, `z` if an older version generated it.
/// `world` is the handle that the functions of the generator contract get.
///
/// # Errors
///
/// When the chunk cannot be read.
pub fn old(world: WorldHandle, x: i32, z: i32) -> Result<Option<OldChunk>, Error> {
    let bytes = read::old(world, x, z).map_err(Error::new)?;
    decode_old_chunk(&bytes).map_err(|e| Error::new(alloc::format!("{e}")))
}

/// Has storage save the surface heights that blending computed for the old chunk at `x`, `z`.
///
/// # Errors
///
/// When the heights are more than a chunk has.
pub fn keep_heights(world: WorldHandle, x: i32, z: i32, heights: &[f32]) -> Result<(), Error> {
    let bytes: alloc::vec::Vec<u8> = heights.iter().flat_map(|h| h.to_le_bytes()).collect();
    read::keep_heights(world, x, z, &bytes).map_err(Error::new)
}
