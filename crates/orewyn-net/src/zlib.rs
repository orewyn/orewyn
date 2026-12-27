//! zlib through libdeflate, with one compressor and one decompressor for each
//! thread.
//!
//! A packet is compressed and decompressed in one call, with both lengths
//! known, which is the case libdeflate is built for. The state of a
//! compressor is hundreds of kilobytes, so it belongs to the thread and not
//! to the connection: memory grows with the I/O threads, not with the
//! players ([ADR-0115](../../../docs/adr/ADR-0115-libdeflate-and-batched-writes.md)).

use std::cell::RefCell;

use libdeflater::{CompressionLvl, Compressor, Decompressor};

/// The most bytes that one byte of deflate data can expand to.
const MAX_RATIO: usize = 1032;

thread_local! {
    /// Level 6, the level of a vanilla server, so the bytes on the wire stay comparable.
    static COMPRESSOR: RefCell<Compressor> = RefCell::new(Compressor::new(CompressionLvl::default()));
    static DECOMPRESSOR: RefCell<Decompressor> = RefCell::new(Decompressor::new());
}

/// Appends `data` as one zlib stream to `out`. `false` if libdeflate refused,
/// with `out` as it was.
pub(crate) fn compress_into(out: &mut Vec<u8>, data: &[u8]) -> bool {
    let start = out.len();
    COMPRESSOR.with_borrow_mut(|c| {
        out.resize(start.saturating_add(c.zlib_compress_bound(data.len())), 0);
        let written = out
            .get_mut(start..)
            .and_then(|room| c.zlib_compress(data, room).ok());
        out.truncate(start.saturating_add(written.unwrap_or(0)));
        written.is_some()
    })
}

/// Decompresses one zlib stream that must hold exactly `len` bytes.
pub(crate) fn decompress(data: &[u8], len: usize) -> Result<Vec<u8>, &'static str> {
    // A length that the data cannot reach is refused before it costs memory.
    if len > data.len().saturating_mul(MAX_RATIO) {
        return Err("data length does not match");
    }
    let mut out = vec![0; len];
    let n = DECOMPRESSOR
        .with_borrow_mut(|d| d.zlib_decompress(data, &mut out))
        .map_err(|_| "bad zlib data")?;
    if n != len {
        return Err("data length does not match");
    }
    Ok(out)
}
