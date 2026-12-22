//! zlib through libdeflate, with one compressor for each core and one
//! decompressor for each thread.
//!
//! A packet is compressed and decompressed in one call, with both lengths
//! known, which is the case libdeflate is built for. The state of a
//! compressor is hundreds of kilobytes, so it belongs to the process and not
//! to the connection: memory grows with the cores, not with the players
//! ([ADR 0150](../../../docs/adr/0150-libdeflate-and-batched-writes.md),
//! [ADR 0155](../../../docs/adr/0155-one-compressor-for-each-core.md)).

use std::cell::RefCell;
use std::sync::{LazyLock, Mutex, MutexGuard, PoisonError};

use libdeflater::{CompressionLvl, Compressor, Decompressor};

/// The most bytes that one byte of deflate data can expand to.
const MAX_RATIO: usize = 1032;

/// The compressors, one for each core, at level 6, the level of a vanilla
/// server, so the bytes on the wire stay comparable. All are made at the
/// first use, so what the instance allocates does not depend on which thread
/// compresses.
static COMPRESSORS: LazyLock<Vec<Mutex<Compressor>>> = LazyLock::new(|| {
    let cores = std::thread::available_parallelism().map_or(1, std::num::NonZero::get);
    std::iter::repeat_with(|| Mutex::new(Compressor::new(CompressionLvl::default())))
        .take(cores)
        .collect()
});

thread_local! {
    static DECOMPRESSOR: RefCell<Decompressor> = RefCell::new(Decompressor::new());
}

/// A free compressor, or the first one once it is free. A poisoned one is
/// usable, because a compressor keeps nothing between two calls.
fn compressor() -> Option<MutexGuard<'static, Compressor>> {
    COMPRESSORS
        .iter()
        .find_map(|c| c.try_lock().ok())
        .or_else(|| {
            let first = COMPRESSORS.first()?;
            Some(first.lock().unwrap_or_else(PoisonError::into_inner))
        })
}

/// Appends `data` as one zlib stream to `out`. `false` if libdeflate refused,
/// with `out` as it was.
pub(crate) fn compress_into(out: &mut Vec<u8>, data: &[u8]) -> bool {
    let start = out.len();
    // There is at least one compressor, so this never returns early.
    let Some(mut c) = compressor() else {
        return false;
    };
    out.resize(start.saturating_add(c.zlib_compress_bound(data.len())), 0);
    let written = out
        .get_mut(start..)
        .and_then(|room| c.zlib_compress(data, room).ok());
    out.truncate(start.saturating_add(written.unwrap_or(0)));
    written.is_some()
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
