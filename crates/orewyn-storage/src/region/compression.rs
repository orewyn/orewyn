//! The compression types of chunk data in a region file.

use std::cell::RefCell;
use std::io::{Read, Write};

use flate2::Compression as Level;
use flate2::read::{GzDecoder, ZlibDecoder};
use libdeflater::{CompressionLvl, Compressor};

use super::{RegionError, lz4};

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

    /// The compression with this type byte, if Orewyn implements it.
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
        let mut out = Vec::new();
        self.compress_into(data, &mut out);
        out.shrink_to_fit();
        out
    }

    /// Appends `data`, compressed, to `out`, which a caller can reuse from chunk to chunk.
    pub fn compress_into(self, data: &[u8], out: &mut Vec<u8>) {
        match self {
            Self::None => out.extend_from_slice(data),
            Self::Lz4 => out.extend_from_slice(&lz4::compress(data)),
            Self::Zlib => zlib(data, out),
            Self::Gzip => {
                let mut encoder = flate2::write::GzEncoder::new(out, Level::default());
                // Writing to a vector does not fail.
                let _ = encoder.write_all(data);
                let _ = encoder.try_finish();
            }
        }
    }

    /// Decompresses `data`. `what` names the chunk in errors.
    ///
    /// # Errors
    ///
    /// Fails if the data is malformed or decompresses to over [`MAX_DECOMPRESSED`].
    pub fn decompress(self, data: &[u8], what: &str) -> Result<Vec<u8>, RegionError> {
        let corrupt = |reason: String| RegionError::corrupt(what, reason);
        match self {
            Self::None => Ok(data.to_vec()),
            Self::Lz4 => lz4::decompress(data, MAX_DECOMPRESSED).map_err(corrupt),
            Self::Zlib => bounded(ZlibDecoder::new(data)).map_err(corrupt),
            Self::Gzip => bounded(GzDecoder::new(data)).map_err(corrupt),
        }
    }
}

/// Appends `data` in the zlib format. libdeflate takes a fraction of the time of a streaming encoder
/// at the same level.
fn zlib(data: &[u8], out: &mut Vec<u8>) {
    thread_local! {
        static COMPRESSOR: RefCell<Compressor> =
            RefCell::new(Compressor::new(CompressionLvl::default()));
    }
    COMPRESSOR.with_borrow_mut(|compressor| {
        let start = out.len();
        out.resize(start + compressor.zlib_compress_bound(data.len()), 0);
        // A buffer of the bound is never too small.
        let target = out.get_mut(start..).unwrap_or_default();
        let written = compressor.zlib_compress(data, target).unwrap_or_default();
        out.truncate(start + written);
    });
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

    /// The output buffer is sized before compressing: data that grows must still fit.
    #[test]
    fn zlib_holds_nothing_and_data_that_does_not_compress() {
        let mut state = 1u32;
        let noise: Vec<u8> = std::iter::repeat_with(|| {
            state = state.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            state.to_le_bytes()[3]
        })
        .take(100_000)
        .collect();
        for data in [Vec::new(), noise] {
            let packed = Compression::Zlib.compress(&data);
            assert_eq!(Compression::Zlib.decompress(&packed, "t").unwrap(), data);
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
