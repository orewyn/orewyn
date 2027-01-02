//! Inflating zlib and gzip chunks with libdeflate, which takes a little over half the time of a
//! streaming decoder.

use std::cell::RefCell;

use libdeflater::{DecompressionError, Decompressor};

/// The largest buffer that a thread keeps for its next chunk. A larger chunk takes its buffer
/// with it, so one outsized chunk does not stay in the memory of every thread that read one.
const KEPT: usize = 4 << 20;

/// The size of the buffer of a thread before its first chunk.
const FIRST: usize = 64 << 10;

/// The wrapper around a deflate stream.
#[derive(Debug, Clone, Copy)]
pub(super) enum Wrapper {
    Zlib,
    Gzip,
}

/// Inflates `data`, but to no more than `limit` bytes. libdeflate writes into a buffer that holds
/// the whole chunk, so one that does not fit is inflated again into twice the room. No size that
/// the data states is believed.
pub(super) fn inflate(wrapper: Wrapper, data: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    thread_local! {
        static STATE: RefCell<(Decompressor, Vec<u8>)> =
            RefCell::new((Decompressor::new(), Vec::new()));
    }
    STATE.with_borrow_mut(|(decompressor, buffer)| {
        let result = fill(wrapper, decompressor, buffer, data, limit);
        let chunk = result.map(|length| take(buffer, length));
        if buffer.len() > KEPT {
            *buffer = Vec::new();
        }
        chunk
    })
}

/// Inflates `data` into the start of `buffer`, which grows up to `limit`. The length of the chunk.
fn fill(
    wrapper: Wrapper,
    decompressor: &mut Decompressor,
    buffer: &mut Vec<u8>,
    data: &[u8],
    limit: usize,
) -> Result<usize, String> {
    loop {
        let room = buffer.len().min(limit);
        let target = buffer.get_mut(..room).unwrap_or_default();
        let result = match wrapper {
            Wrapper::Zlib => decompressor.zlib_decompress(data, target),
            Wrapper::Gzip => decompressor.gzip_decompress(data, target),
        };
        match result {
            Ok(length) => return Ok(length),
            Err(DecompressionError::BadData) => {
                return Err("the compressed data is cut short or corrupt".into());
            }
            Err(DecompressionError::InsufficientSpace) if room >= limit => {
                return Err("decompresses to over the size limit".into());
            }
            Err(DecompressionError::InsufficientSpace) => {
                buffer.resize(room.saturating_mul(2).max(FIRST).min(limit), 0);
            }
        }
    }
}

/// The first `length` bytes of `buffer`: a copy, or the buffer itself if it is not to be kept.
fn take(buffer: &mut Vec<u8>, length: usize) -> Vec<u8> {
    if buffer.len() <= KEPT {
        return buffer.get(..length).unwrap_or_default().to_vec();
    }
    let mut chunk = std::mem::take(buffer);
    chunk.truncate(length);
    chunk.shrink_to_fit();
    chunk
}

#[cfg(test)]
mod tests;
