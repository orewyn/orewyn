//! The check for a server list icon.

const PNG_SIGNATURE: &[u8] = b"\x89PNG\r\n\x1a\n";

/// Why bytes are not a usable icon.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PngError {
    /// The signature is missing.
    #[error("is not a PNG file")]
    NotPng,
    /// The IHDR chunk is missing or cut short.
    #[error("has no valid PNG header")]
    NoHeader,
    /// The size is not 64 x 64.
    #[error("is {width}x{height}; the client needs 64x64")]
    WrongSize {
        /// The width found.
        width: u32,
        /// The height found.
        height: u32,
    },
}

/// Checks the PNG signature and the IHDR size.
///
/// # Errors
///
/// Fails if the bytes are not a PNG or the image is not 64 x 64.
pub fn check_png_64x64(bytes: &[u8]) -> Result<(), PngError> {
    if !bytes.starts_with(PNG_SIGNATURE) {
        return Err(PngError::NotPng);
    }
    // The IHDR chunk follows the signature: length (4), type (4), width (4), height (4).
    let dim = |at: usize| -> Option<u32> {
        let b = bytes.get(at..at.checked_add(4)?)?;
        Some(u32::from_be_bytes(b.try_into().ok()?))
    };
    match (bytes.get(12..16), dim(16), dim(20)) {
        (Some(b"IHDR"), Some(64), Some(64)) => Ok(()),
        (Some(b"IHDR"), Some(width), Some(height)) => Err(PngError::WrongSize { width, height }),
        _ => Err(PngError::NoHeader),
    }
}
