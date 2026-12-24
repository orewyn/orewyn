//! The compression types of chunk data in a region file.

use std::io::{Read, Write};

use flate2::Compression as Level;
use flate2::read::{GzDecoder, ZlibDecoder};
use flate2::write::ZlibEncoder;

use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::lz4;

/// The most a chunk may decompress to. Real chunks are under a few MiB.
pub const MAX_DECOMPRESSED: usize = 256 << 20;

/// How a chunk is compressed in a region file.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[non_exhaustive]
pub enum Compression {
    /// gzip, written by very old versions.
    Gzip,
    /// zlib, the default of vanilla.
    #[default]
    Zlib,
    /// No compression.
    None,
    /// LZ4, in the block stream that vanilla writes.
    Lz4,
}

impl Compression {
    /// The type byte in the chunk header.
    #[must_use]
    pub const fn id(self) -> u8 {
        match self {
            Self::Gzip => 1,
            Self::Zlib => 2,
            Self::None => 3,
            Self::Lz4 => 4,
        }
    }

    /// The compression with this type byte, if orewyn implements it.
    #[must_use]
    pub const fn from_id(id: u8) -> Option<Self> {
        match id {
            1 => Some(Self::Gzip),
            2 => Some(Self::Zlib),
            3 => Some(Self::None),
            4 => Some(Self::Lz4),
            _ => None,
        }
    }

    /// Compresses `data`.
    #[must_use]
    pub fn compress(self, data: &[u8]) -> Vec<u8> {
        match self {
            Self::None => data.to_vec(),
            Self::Lz4 => lz4::compress(data),
            Self::Zlib => {
                let mut encoder = ZlibEncoder::new(Vec::new(), Level::default());
                // Writing to a Vec cannot fail.
                let _ = encoder.write_all(data);
                encoder.finish().unwrap_or_default()
            }
            Self::Gzip => {
                let mut encoder = flate2::write::GzEncoder::new(Vec::new(), Level::default());
                let _ = encoder.write_all(data);
                encoder.finish().unwrap_or_default()
            }
        }
    }

    /// Decompresses `data`. `what` names the chunk in errors.
    ///
    /// # Errors
    ///
    /// Fails if the data is malformed or decompresses to over [`MAX_DECOMPRESSED`].
    pub fn decompress(self, data: &[u8], what: &str) -> Result<Vec<u8>, AnvilError> {
        let corrupt = |reason: String| AnvilError::corrupt(what, reason);
        match self {
            Self::None => Ok(data.to_vec()),
            Self::Lz4 => lz4::decompress(data, MAX_DECOMPRESSED).map_err(corrupt),
            Self::Zlib => bounded(ZlibDecoder::new(data)).map_err(corrupt),
            Self::Gzip => bounded(GzDecoder::new(data)).map_err(corrupt),
        }
    }
}

/// Reads a decoder to its end, but never more than the limit.
fn bounded(reader: impl Read) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    let limit = u64::try_from(MAX_DECOMPRESSED).unwrap_or(u64::MAX);
    reader
        .take(limit + 1)
        .read_to_end(&mut out)
        .map_err(|e| e.to_string())?;
    if out.len() > MAX_DECOMPRESSED {
        return Err("decompresses to over the size limit".into());
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_type_round_trips() {
        let data: Vec<u8> = (0..20_000u32).map(|i| (i % 13) as u8).collect();
        for c in [
            Compression::Gzip,
            Compression::Zlib,
            Compression::None,
            Compression::Lz4,
        ] {
            assert_eq!(Compression::from_id(c.id()), Some(c));
            assert_eq!(
                c.decompress(&c.compress(&data), "t").unwrap(),
                data,
                "{c:?}"
            );
        }
    }

    #[test]
    fn unknown_ids_are_none() {
        assert_eq!(Compression::from_id(0), None);
        assert_eq!(Compression::from_id(127), None);
    }

    #[test]
    fn garbage_is_an_error() {
        assert!(Compression::Zlib.decompress(&[1, 2, 3], "t").is_err());
        assert!(Compression::Gzip.decompress(&[1, 2, 3], "t").is_err());
    }
}
