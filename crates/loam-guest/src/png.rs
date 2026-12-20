//! A 64 x 64 PNG built at run time, so a plugin can set an icon without a
//! compression library. The image is indexed colour with stored (not
//! compressed) data, which is valid and about 4 KiB.

use alloc::vec::Vec;

/// An icon with a diagonal colour gradient. `hue` shifts the colours, so
/// a plugin can show a different icon on each ping.
#[must_use]
pub fn gradient_64(hue: u8) -> Vec<u8> {
    let palette: Vec<u8> = (0..=255u8)
        .flat_map(|i| {
            let v = i.wrapping_add(hue);
            [v, 255 - v / 2, v.wrapping_mul(3)]
        })
        .collect();
    let mut raw = Vec::with_capacity(64 * 65);
    for y in 0..64u8 {
        raw.push(0); // filter: none
        for x in 0..64u8 {
            raw.push(x.wrapping_add(y).wrapping_mul(2));
        }
    }
    let mut png = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&64u32.to_be_bytes());
    ihdr.extend_from_slice(&64u32.to_be_bytes());
    ihdr.extend_from_slice(&[8, 3, 0, 0, 0]); // 8 bit, indexed
    chunk(&mut png, *b"IHDR", &ihdr);
    chunk(&mut png, *b"PLTE", &palette);
    chunk(&mut png, *b"IDAT", &zlib_stored(&raw));
    chunk(&mut png, *b"IEND", &[]);
    png
}

fn chunk(out: &mut Vec<u8>, kind: [u8; 4], data: &[u8]) {
    out.extend_from_slice(&u32::try_from(data.len()).unwrap_or(0).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(&kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// A zlib stream of stored blocks.
fn zlib_stored(data: &[u8]) -> Vec<u8> {
    let mut out = alloc::vec![0x78, 0x01];
    let mut blocks = data.chunks(65535).peekable();
    while let Some(block) = blocks.next() {
        out.push(u8::from(blocks.peek().is_none()));
        let len = u16::try_from(block.len()).unwrap_or(0);
        out.extend_from_slice(&len.to_le_bytes());
        out.extend_from_slice(&(!len).to_le_bytes());
        out.extend_from_slice(block);
    }
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

fn adler32(data: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for byte in data {
        a = (a + u32::from(*byte)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for byte in data {
        crc ^= u32::from(*byte);
        for _ in 0..8 {
            crc = if crc & 1 == 1 {
                (crc >> 1) ^ 0xEDB8_8320
            } else {
                crc >> 1
            };
        }
    }
    !crc
}
