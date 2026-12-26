//! A bucket: the chunks of one square of a region, compressed as one zstd stream. Each chunk is
//! a `u32` size (its NBT plus the 8 bytes of the timestamp, or 0), a `u64` timestamp and the NBT.

use std::io::Read;

use crate::storage::anvil::compression::MAX_DECOMPRESSED;

/// The most that the chunks of a region may expand to, and the largest file.
pub(super) const MAX_REGION: usize = 512 << 20;

/// One chunk slot.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(super) struct Record {
    pub timestamp: u64,
    /// The named-root NBT; empty when the chunk is not stored.
    pub nbt: Vec<u8>,
}

/// Compresses the slots of a bucket. A bucket with no chunk and no timestamp is empty.
pub(super) fn pack(records: &[Record]) -> Result<Vec<u8>, String> {
    if records.iter().all(|r| *r == Record::default()) {
        return Ok(Vec::new());
    }
    let mut out = Vec::new();
    for record in records {
        let size = match record.nbt.len() {
            0 => 0,
            n if n <= MAX_DECOMPRESSED => u32::try_from(n + 8).map_err(|e| e.to_string())?,
            n => return Err(format!("a chunk of {n} bytes is over the limit")),
        };
        out.extend_from_slice(&size.to_be_bytes());
        out.extend_from_slice(&record.timestamp.to_be_bytes());
        out.extend_from_slice(&record.nbt);
    }
    crate::storage::zstd::compress(&out).map_err(|e| e.to_string())
}

/// The `slots` chunk slots of a compressed bucket. Only what the slots need is decompressed,
/// and anything after them is refused. The NBT of each slot is taken from `left` before it is
/// read, also when the bucket turns out to be bad.
pub(super) fn unpack(bucket: &[u8], slots: usize, left: &mut usize) -> Result<Vec<Record>, String> {
    if bucket.is_empty() {
        return Ok(vec![Record::default(); slots]);
    }
    let mut input = crate::storage::zstd::reader(bucket).map_err(|e| e.to_string())?;
    let mut records = Vec::with_capacity(slots);
    for _ in 0..slots {
        let size = u32::from_be_bytes(read(&mut input)?);
        let timestamp = u64::from_be_bytes(read(&mut input)?);
        let length = match size {
            0 => 0,
            n => usize::try_from(n)
                .ok()
                .and_then(|n| n.checked_sub(8))
                .filter(|n| *n <= MAX_DECOMPRESSED)
                .ok_or_else(|| format!("bad chunk size {n}"))?,
        };
        *left = left
            .checked_sub(length)
            .ok_or("the chunks of the region are over the size limit")?;
        records.push(Record {
            timestamp,
            nbt: read_vec(&mut input, length)?,
        });
    }
    if input.read(&mut [0]).map_err(|e| e.to_string())? != 0 {
        return Err("a bucket holds more than its chunks".to_owned());
    }
    Ok(records)
}

/// The next `N` bytes of a stream.
fn read<const N: usize>(input: &mut impl Read) -> Result<[u8; N], String> {
    let mut bytes = [0; N];
    input.read_exact(&mut bytes).map_err(|e| e.to_string())?;
    Ok(bytes)
}

/// The next `n` bytes of a stream. The buffer grows as they arrive.
fn read_vec(input: &mut impl Read, n: usize) -> Result<Vec<u8>, String> {
    let mut bytes = Vec::new();
    let limit = u64::try_from(n).map_err(|e| e.to_string())?;
    input
        .take(limit)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() != n {
        return Err("the data ends early".to_owned());
    }
    Ok(bytes)
}

/// The next `N` bytes of `input`.
pub(super) fn take<const N: usize>(input: &mut &[u8]) -> Result<[u8; N], String> {
    let (head, rest) = input
        .split_first_chunk::<N>()
        .ok_or("the data ends early")?;
    *input = rest;
    Ok(*head)
}

/// The next `n` bytes of `input`.
pub(super) fn take_slice<'a>(input: &mut &'a [u8], n: usize) -> Result<&'a [u8], String> {
    let (head, rest) = input.split_at_checked(n).ok_or("the data ends early")?;
    *input = rest;
    Ok(head)
}
