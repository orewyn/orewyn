//! Bounded zstd: the one reader and writer of the formats that compress with it.

use std::io::{self, Read as _};

/// The level that the formats write. It is zstd's own default.
pub const LEVEL: i32 = 3;

/// The level of what never leaves the process: the fastest of zstd's own.
pub const FAST: i32 = 1;

/// Compresses `data` at [`LEVEL`].
///
/// # Errors
///
/// Fails if zstd fails, for example when memory runs out.
pub fn compress(data: &[u8]) -> io::Result<Vec<u8>> {
    compress_at(data, LEVEL)
}

/// Compresses `data` at `level`.
///
/// # Errors
///
/// As [`compress`].
pub fn compress_at(data: &[u8], level: i32) -> io::Result<Vec<u8>> {
    ::zstd::stream::encode_all(data, level)
}

/// The bytes of `data` as they are decompressed, for a reader that knows how many it needs
/// and reads no more.
///
/// # Errors
///
/// Fails if the decoder cannot be set up.
pub fn reader(data: &[u8]) -> io::Result<impl io::Read + '_> {
    ::zstd::stream::read::Decoder::new(data)
}

/// Decompresses `data`, refusing more than `max` bytes of output.
///
/// # Errors
///
/// Fails if the data is not zstd or expands past `max`. The output buffer grows as data arrives,
/// so a small input that claims a large size allocates only what it really holds.
pub fn decompress(data: &[u8], max: usize) -> io::Result<Vec<u8>> {
    let decoder = reader(data)?;
    let limit = u64::try_from(max).unwrap_or(u64::MAX);
    let mut out = Vec::new();
    decoder
        .take(limit.saturating_add(1))
        .read_to_end(&mut out)?;
    if out.len() > max {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("the data expands past {max} bytes"),
        ));
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_up_to_the_limit() {
        let data = vec![7u8; 100_000];
        let packed = compress(&data).unwrap();
        assert_eq!(decompress(&packed, data.len()).unwrap(), data);
        assert!(decompress(&packed, data.len() - 1).is_err());
        assert!(decompress(b"not zstd", 100).is_err());
    }
}
