//! The LZ4 block stream that vanilla writes (lz4-java's `LZ4BlockOutputStream`):
//! blocks with a magic, a token, two lengths and an xxHash32 checksum.

use xxhash_rust::xxh32::xxh32;

const MAGIC: &[u8; 8] = b"LZ4Block";
const HEADER: usize = 21;
const RAW: u8 = 0x10;
const LZ4: u8 = 0x20;
const CHECKSUM_SEED: u32 = 0x9747_B28C;
const CHECKSUM_MASK: u32 = 0x0FFF_FFFF;
/// The block size of vanilla's writer, and the largest block orewyn accepts.
const BLOCK: usize = 1 << 16;
const MAX_BLOCK: usize = 1 << 25;
/// `ponytail:` a fixed level field, as lz4-java writes for 64 KiB blocks.
const LEVEL: u8 = 6;

fn checksum(data: &[u8]) -> u32 {
    xxh32(data, CHECKSUM_SEED) & CHECKSUM_MASK
}

fn le_u32(bytes: &[u8]) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(..4)?.try_into().ok()?))
}

/// Compresses `data` into an LZ4 block stream.
pub fn compress(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 2 + HEADER * 2);
    for block in data.chunks(BLOCK) {
        let packed = lz4_flex::block::compress(block);
        let (token, body) = if packed.len() < block.len() {
            (LZ4, packed.as_slice())
        } else {
            (RAW, block)
        };
        write_block(&mut out, token, body, block);
    }
    // The end marker: an empty raw block with no checksum.
    out.extend_from_slice(MAGIC);
    out.push(RAW | LEVEL);
    out.extend_from_slice(&[0; 12]);
    out
}

fn write_block(out: &mut Vec<u8>, token: u8, body: &[u8], original: &[u8]) {
    out.extend_from_slice(MAGIC);
    out.push(token | LEVEL);
    // Blocks are at most 64 KiB, so the lengths fit.
    out.extend_from_slice(&u32::try_from(body.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&u32::try_from(original.len()).unwrap_or(0).to_le_bytes());
    out.extend_from_slice(&checksum(original).to_le_bytes());
    out.extend_from_slice(body);
}

/// Decompresses an LZ4 block stream.
///
/// # Errors
///
/// Returns the reason if the stream is malformed, cut short, or a checksum
/// differs. `limit` bounds the output size.
pub fn decompress(mut input: &[u8], limit: usize) -> Result<Vec<u8>, String> {
    let mut out = Vec::new();
    loop {
        let header = input.get(..HEADER).ok_or("cut short in a block header")?;
        if header.get(..8) != Some(MAGIC.as_slice()) {
            return Err("a block has no LZ4Block magic".into());
        }
        let token = *header.get(8).ok_or("cut short")?;
        let packed = le_u32(header.get(9..).ok_or("cut short")?).ok_or("cut short")?;
        let original = le_u32(header.get(13..).ok_or("cut short")?).ok_or("cut short")?;
        let expected = le_u32(header.get(17..).ok_or("cut short")?).ok_or("cut short")?;
        let packed = usize::try_from(packed).map_err(|_| "block too large")?;
        let original = usize::try_from(original).map_err(|_| "block too large")?;
        if packed > MAX_BLOCK || original > MAX_BLOCK {
            return Err("a block is over the size limit".into());
        }
        if original == 0 {
            return Ok(out);
        }
        if out.len().saturating_add(original) > limit {
            return Err("the output is over the size limit".into());
        }
        let body = input
            .get(HEADER..HEADER + packed)
            .ok_or("cut short in a block body")?;
        let block = match token & 0xF0 {
            RAW if packed == original => body.to_vec(),
            LZ4 => lz4_flex::block::decompress(body, original).map_err(|e| e.to_string())?,
            _ => return Err("a block has an unknown method".into()),
        };
        if checksum(&block) != expected {
            return Err("a block checksum differs".into());
        }
        out.extend_from_slice(&block);
        input = input.get(HEADER + packed..).unwrap_or_default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trips_across_blocks() {
        for len in [0, 1, 1000, BLOCK, BLOCK + 7, 3 * BLOCK] {
            let data: Vec<u8> = (0..len).map(|i| u8::try_from(i % 7).unwrap()).collect();
            assert_eq!(decompress(&compress(&data), usize::MAX).unwrap(), data);
        }
    }

    #[test]
    fn incompressible_data_is_stored_raw() {
        let mut x = 12345u32;
        let data: Vec<u8> = (0..5000)
            .map(|_| {
                x = x.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
                x.to_le_bytes()[2]
            })
            .collect();
        let packed = compress(&data);
        assert_eq!(packed[8] & 0xF0, RAW);
        assert_eq!(decompress(&packed, usize::MAX).unwrap(), data);
    }

    #[test]
    fn a_flipped_byte_is_refused() {
        let mut packed = compress(&[7; 100]);
        let last = packed.len() - HEADER - 1;
        packed[last] ^= 1;
        assert!(decompress(&packed, usize::MAX).is_err());
        assert!(decompress(&packed[..10], usize::MAX).is_err());
    }

    #[test]
    fn the_limit_bounds_the_output() {
        assert!(decompress(&compress(&[0; 1000]), 999).is_err());
    }
}
