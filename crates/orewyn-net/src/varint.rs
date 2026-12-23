//! The VarInt helpers framing needs. `orewyn-net` does not depend on
//! `orewyn-protocol`, so it has its own two small functions.

/// Writes `value` as a VarInt.
pub fn write(out: &mut Vec<u8>, value: u32) {
    let mut v = value;
    loop {
        let byte = u8::try_from(v & 0x7f).unwrap_or(0);
        v >>= 7;
        if v == 0 {
            out.push(byte);
            return;
        }
        out.push(byte | 0x80);
    }
}

/// `value` as a VarInt: its bytes and how many of them count.
pub fn encode(value: u32) -> ([u8; 5], usize) {
    let mut bytes = [0; 5];
    let mut v = value;
    let mut used = 0;
    for slot in &mut bytes {
        *slot = u8::try_from(v & 0x7f).unwrap_or(0);
        v >>= 7;
        used += 1;
        if v == 0 {
            break;
        }
        *slot |= 0x80;
    }
    (bytes, used)
}

/// The result of reading a VarInt from the front of a buffer.
#[derive(Debug, PartialEq, Eq)]
pub enum Read {
    /// The value and the number of bytes it took.
    Done(u32, usize),
    /// More bytes are needed.
    Incomplete,
    /// Longer than `max_bytes`.
    TooLong,
}

/// Reads a VarInt of at most `max_bytes` bytes.
pub fn read(buf: &[u8], max_bytes: usize) -> Read {
    let mut value = 0u32;
    for (i, byte) in buf.iter().take(max_bytes).enumerate() {
        let shift = u32::try_from(i.saturating_mul(7)).unwrap_or(u32::MAX);
        value |= u32::from(byte & 0x7f).checked_shl(shift).unwrap_or(0);
        if byte & 0x80 == 0 {
            return Read::Done(value, i.saturating_add(1));
        }
    }
    if buf.len() >= max_bytes {
        Read::TooLong
    } else {
        Read::Incomplete
    }
}
