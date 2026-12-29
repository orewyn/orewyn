//! Writing chunks into the region files of an open world. Threads save at the same time:
//! only the reads and writes of each region file take turns.

use std::time::{SystemTime, UNIX_EPOCH};

use orewyn_shared::world::Chunk;
use orewyn_shared::world::poi::points_in;

use super::{Open, lock};
use crate::compression::Compression;
use crate::container::RegionFormat;
use crate::region::ChunkData;

/// The chunks that are encoded before they are written, so a large save does not hold them all.
const SAVE_BATCH: usize = 64;

impl Open {
    /// Writes `chunks` into region files of `format`.
    pub(super) fn save(&self, format: RegionFormat, chunks: &[Chunk]) -> Result<(), String> {
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| u32::try_from(d.as_secs()).unwrap_or(u32::MAX));
        // Sorted by region, so that a batch shares its region file and its syncs.
        let mut chunks: Vec<&Chunk> = chunks.iter().collect();
        chunks.sort_by_key(|c| (c.pos.x >> 5, c.pos.z >> 5));
        // Each region file is written once for each batch of its chunks, so a format that
        // writes the file whole takes all of them at once.
        let size = if format.rewrites_whole {
            usize::MAX
        } else {
            SAVE_BATCH
        };
        let regions =
            chunks.chunk_by(|a, b| (a.pos.x >> 5, a.pos.z >> 5) == (b.pos.x >> 5, b.pos.z >> 5));
        for batch in regions.flat_map(|region| region.chunks(size)) {
            let mut encoded = Vec::with_capacity(batch.len());
            for chunk in batch {
                let mut nbt = self.codec.encode(chunk).map_err(|e| e.to_string())?;
                lock(&self.blending).add_to(chunk.pos, &mut nbt);
                if nbt.get("blending_data").is_some() {
                    self.old_regions.add(chunk.pos);
                }
                let version = self.codec.data_version;
                let points = points_in(chunk, &self.codec.registries.blocks, |_| true);
                self.sidecars
                    .split(chunk.pos, version, &mut nbt, &points, now)
                    .map_err(|e| e.to_string())?;
                let mut bytes = Vec::new();
                nbt.encode_named("", &mut bytes);
                encoded.push((chunk.pos.x, chunk.pos.z, bytes));
            }
            let batch: Vec<ChunkData<'_>> = encoded
                .iter()
                .map(|(x, z, bytes)| (*x, *z, bytes.as_slice()))
                .collect();
            self.regions
                .write_chunks(&batch, Compression::Zlib, now)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }
}
