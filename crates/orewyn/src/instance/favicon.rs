//! The server list icon.

use std::path::Path;

use anyhow::Context as _;

/// Reads a 64x64 PNG.
///
/// # Errors
///
/// Fails if the file cannot be read or is not a 64x64 PNG.
pub(crate) fn load(path: &Path) -> anyhow::Result<Vec<u8>> {
    let bytes =
        std::fs::read(path).with_context(|| format!("reading favicon {}", path.display()))?;
    crate::model::check_png_64x64(&bytes).with_context(|| format!("favicon {}", path.display()))?;
    Ok(bytes)
}
