//! The bytes of a Linear file, as the tools of its author write and read them
//! (`LINEAR.md`, `LINEARv2.md` and `mclinear.py` on their `linearv2` branch).
//!
//! Versions 1 and 2 compress the whole region as one stream. The grid version, which that
//! code numbers 3 and its document calls version 2, compresses squares of chunks on their
//! own. orewyn reads all of them and writes the grid version
//! ([ADR-0251](../../../../../docs/adr/ADR-0251-linear-region-files.md)).

use xxhash_rust::xxh64::xxh64;

use super::bucket::{self, Record, take, take_slice};

const SIGNATURE: [u8; 8] = 0xc3ff_1318_3cca_9d9a_u64.to_be_bytes();
const GRID_VERSION: u8 = 3;
/// The grid that orewyn writes: 64 buckets of 16 chunks, the default of the author's code.
const GRID: usize = 8;
const SIDE: usize = 32;
pub(super) const CHUNKS: usize = SIDE * SIDE;

/// A region in memory: compressed buckets, in the order of the file.
#[derive(Debug, Clone)]
pub(super) struct Layout {
    grid: usize,
    pub buckets: Vec<Vec<u8>>,
    /// The `NBT features` dictionary of the file, kept as it was.
    features: Vec<u8>,
}

impl Layout {
    pub(super) fn empty() -> Self {
        Self {
            grid: GRID,
            buckets: vec![Vec::new(); GRID * GRID],
            features: vec![0],
        }
    }

    /// Chunk slots in each bucket.
    pub(super) const fn slots(&self) -> usize {
        CHUNKS / (self.grid * self.grid)
    }

    /// The bucket and slot of the chunk at table index `x + 32 z`.
    pub(super) const fn place(&self, index: usize) -> (usize, usize) {
        let side = SIDE / self.grid;
        let (x, z) = (index % SIDE, index / SIDE);
        (x / side * self.grid + z / side, x % side * side + z % side)
    }

    pub(super) fn parse(file: &[u8]) -> Result<Self, String> {
        let body = file
            .strip_prefix(&SIGNATURE)
            .and_then(|f| f.strip_suffix(&SIGNATURE))
            .ok_or("this is not a whole Linear file")?;
        let mut input = body;
        match take::<1>(&mut input)? {
            [1 | 2] => Self::parse_stream(input),
            [GRID_VERSION] => Self::parse_grid(input),
            [version] => Err(format!("unsupported Linear version {version}")),
        }
    }

    /// Versions 1 and 2: a table of sizes and timestamps and then the chunks, in one stream.
    fn parse_stream(mut input: &[u8]) -> Result<Self, String> {
        // Newest timestamp, level, chunk count, length, reserved.
        take::<11>(&mut input)?;
        let length = u32::from_be_bytes(take(&mut input)?);
        take::<8>(&mut input)?;
        let length = usize::try_from(length).map_err(|e| e.to_string())?;
        let data = take_slice(&mut input, length)?;
        let data = orewyn_storage::zstd::decompress(data, bucket::MAX_REGION)
            .map_err(|e| e.to_string())?;
        let mut table = data.as_slice();
        let mut chunks = take_slice(&mut table, CHUNKS * 8)?;
        let mut entries = table_entries(&mut chunks)?;
        let mut body = table;
        for (record, size) in &mut entries {
            record.nbt = take_slice(&mut body, *size)?.to_vec();
        }
        let mut layout = Self::empty();
        let mut buckets = vec![vec![Record::default(); layout.slots()]; layout.buckets.len()];
        for (index, (record, _)) in entries.into_iter().enumerate() {
            let (b, slot) = layout.place(index);
            if let Some(target) = buckets.get_mut(b).and_then(|b| b.get_mut(slot)) {
                *target = record;
            }
        }
        for (packed, records) in layout.buckets.iter_mut().zip(buckets) {
            *packed = bucket::pack(&records)?;
        }
        Ok(layout)
    }

    fn parse_grid(mut input: &[u8]) -> Result<Self, String> {
        take::<8>(&mut input)?;
        let [grid] = take::<1>(&mut input)?;
        let grid = usize::from(grid);
        if !grid.is_power_of_two() || grid > SIDE {
            return Err(format!("bad grid size {grid}"));
        }
        // Region x and z, which the file name says too, and the bitmap of stored chunks,
        // which the author's document says not to rely on.
        take::<8>(&mut input)?;
        take::<128>(&mut input)?;
        let features = features(&mut input)?;
        let mut sizes = Vec::with_capacity(grid * grid);
        for _ in 0..grid * grid {
            let size = u32::from_be_bytes(take(&mut input)?);
            take::<1>(&mut input)?;
            let hash = u64::from_be_bytes(take(&mut input)?);
            sizes.push((usize::try_from(size).map_err(|e| e.to_string())?, hash));
        }
        let mut buckets = Vec::with_capacity(sizes.len());
        for (size, hash) in sizes {
            let data = take_slice(&mut input, size)?;
            if size > 0 && xxh64(data, 0) != hash {
                return Err("a bucket does not match its hash".to_owned());
            }
            buckets.push(data.to_vec());
        }
        Ok(Self {
            grid,
            buckets,
            features,
        })
    }

    /// The file in the grid version. `stored` says for each chunk of the table whether it
    /// is stored.
    pub(super) fn encode(
        &self,
        region: (i32, i32),
        newest: u64,
        stored: &[bool],
    ) -> Result<Vec<u8>, String> {
        let mut out = SIGNATURE.to_vec();
        out.push(GRID_VERSION);
        out.extend_from_slice(&newest.to_be_bytes());
        out.push(u8::try_from(self.grid).map_err(|e| e.to_string())?);
        out.extend_from_slice(&region.0.to_be_bytes());
        out.extend_from_slice(&region.1.to_be_bytes());
        out.extend(stored.chunks(8).map(|byte| {
            byte.iter()
                .enumerate()
                .fold(0u8, |all, (i, set)| all | (u8::from(*set) << (7 - i)))
        }));
        out.extend_from_slice(&self.features);
        for packed in &self.buckets {
            let size = u32::try_from(packed.len()).map_err(|e| e.to_string())?;
            out.extend_from_slice(&size.to_be_bytes());
            out.push(u8::try_from(orewyn_storage::zstd::LEVEL).map_err(|e| e.to_string())?);
            out.extend_from_slice(&xxh64(packed, 0).to_be_bytes());
        }
        for packed in &self.buckets {
            out.extend_from_slice(packed);
        }
        out.extend_from_slice(&SIGNATURE);
        Ok(out)
    }
}

/// The table of a one-stream file: for each chunk its timestamp and size.
fn table_entries(table: &mut &[u8]) -> Result<Vec<(Record, usize)>, String> {
    (0..CHUNKS)
        .map(|_| {
            let size = u32::from_be_bytes(take(table)?);
            let timestamp = u32::from_be_bytes(take(table)?);
            let record = Record {
                timestamp: u64::from(timestamp),
                nbt: Vec::new(),
            };
            Ok((record, usize::try_from(size).map_err(|e| e.to_string())?))
        })
        .collect()
}

/// The raw `NBT features` dictionary: length-prefixed keys with a `u32` each, then a 0.
fn features(input: &mut &[u8]) -> Result<Vec<u8>, String> {
    let start = *input;
    loop {
        let [length] = take::<1>(input)?;
        if length == 0 {
            return Ok(start[..start.len() - input.len()].to_vec());
        }
        take_slice(input, usize::from(length) + 4)?;
    }
}
