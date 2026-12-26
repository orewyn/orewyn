//! Gzip-compressed NBT files, as `level.dat` and the player data are.

use std::io::Write;
use std::path::Path;

use flate2::Compression as Level;
use flate2::write::GzEncoder;

use crate::storage::anvil::error::AnvilError;
use crate::storage::file::create_fresh;
use crate::wire::NbtCompound;

/// `nbt` as a gzip-compressed file holds it.
pub(crate) fn encode_gzip_nbt(nbt: &NbtCompound) -> std::io::Result<Vec<u8>> {
    let mut raw = Vec::new();
    nbt.encode_named("", &mut raw);
    let mut gz = GzEncoder::new(Vec::new(), Level::default());
    gz.write_all(&raw)?;
    gz.finish()
}

/// Writes gzip-compressed NBT through a temporary file, so a crash keeps the old file.
pub(crate) fn write_gzip_nbt(path: &Path, nbt: &NbtCompound) -> Result<(), AnvilError> {
    let bytes = encode_gzip_nbt(nbt).map_err(|e| AnvilError::io(path, e))?;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| AnvilError::io(dir, e))?;
    }
    let tmp = path.with_extension("dat_new");
    create_fresh(&tmp)
        .and_then(|mut file| file.write_all(&bytes))
        .map_err(|e| AnvilError::io(&tmp, e))?;
    std::fs::rename(&tmp, path).map_err(|e| AnvilError::io(path, e))
}
