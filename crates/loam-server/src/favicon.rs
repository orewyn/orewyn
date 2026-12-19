//! The server list icon.

use std::path::Path;

use anyhow::{Context as _, bail};
use base64::Engine as _;

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Reads a 64x64 PNG and returns it as a data URL for the status JSON.
///
/// # Errors
///
/// Fails if the file cannot be read or is not a 64x64 PNG.
pub(crate) fn load(path: &Path) -> anyhow::Result<String> {
    let bytes =
        std::fs::read(path).with_context(|| format!("reading favicon {}", path.display()))?;
    check(&bytes).with_context(|| format!("favicon {}", path.display()))?;
    let b64 = base64::engine::general_purpose::STANDARD.encode(&bytes);
    Ok(format!("data:image/png;base64,{b64}"))
}

/// Checks the PNG signature and the IHDR size.
fn check(bytes: &[u8]) -> anyhow::Result<()> {
    if !bytes.starts_with(PNG_SIGNATURE) {
        bail!("is not a PNG file");
    }
    // The IHDR chunk follows the signature: length (4), type (4), width (4), height (4).
    let dim = |at: usize| -> Option<u32> {
        let b = bytes.get(at..at.checked_add(4)?)?;
        Some(u32::from_be_bytes(b.try_into().ok()?))
    };
    match (bytes.get(12..16), dim(16), dim(20)) {
        (Some(b"IHDR"), Some(64), Some(64)) => Ok(()),
        (Some(b"IHDR"), Some(w), Some(h)) => bail!("is {w}x{h}; the client needs 64x64"),
        _ => bail!("has no valid PNG header"),
    }
}
