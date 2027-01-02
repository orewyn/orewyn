//! Gzip-compressed NBT files, as `level.dat` and the player data are.

use std::io::Write;
use std::path::Path;

use flate2::Compression as Level;
use flate2::write::GzEncoder;

use crate::error::AnvilError;
use crate::wire::NbtCompound;
use orewyn_storage::file::write_atomic;

/// `nbt` as a gzip-compressed file holds it.
pub(crate) fn encode_gzip_nbt(nbt: &NbtCompound) -> std::io::Result<Vec<u8>> {
    let mut raw = Vec::new();
    nbt.encode_named("", &mut raw);
    let mut gz = GzEncoder::new(Vec::new(), Level::default());
    gz.write_all(&raw)?;
    gz.finish()
}

/// Writes gzip-compressed NBT with [`write_atomic`], so a crash keeps the old file or the
/// new one.
pub(crate) fn write_gzip_nbt(path: &Path, nbt: &NbtCompound) -> Result<(), AnvilError> {
    let bytes = encode_gzip_nbt(nbt).map_err(|e| AnvilError::io(path, e))?;
    write_atomic(path, &bytes).map_err(|e| AnvilError::io(path, e))
}
