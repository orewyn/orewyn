//! Writing chunks into the region files of an open world. Threads save at the same time:
//! only the reads and writes of each region file take turns.

use orewyn_shared::world::Chunk;
use orewyn_shared::world::poi::points_in;

use super::{Open, lock};
use crate::container::RegionFormat;
use crate::dimensions::SaveWorlds;
use crate::model::saving::Held;
use crate::region::ChunkData;
use crate::wire::NbtCompound;

/// The chunks that are encoded before they are written, so a large save does not hold them all.
const SAVE_BATCH: usize = 64;

impl Open {
    /// Writes `chunks` into region files of `format`. A chunk is encoded and compressed into
    /// buffers that the next one reuses.
    pub(super) fn save(
        &self,
        format: RegionFormat,
        now: u32,
        worlds: &SaveWorlds,
        mut chunks: Vec<(&Chunk, &Held)>,
    ) -> Result<(), String> {
        // Sorted by region, so that a batch shares its region file and its syncs.
        chunks.sort_by_key(|(c, _)| (c.pos.x >> 5, c.pos.z >> 5));
        // Each region file is written once for each batch of its chunks, so a format that
        // writes the file whole takes all of them at once.
        let size = if format.rewrites_whole {
            usize::MAX
        } else {
            SAVE_BATCH
        };
        let regions = chunks.chunk_by(|(a, _), (b, _)| {
            (a.pos.x >> 5, a.pos.z >> 5) == (b.pos.x >> 5, b.pos.z >> 5)
        });
        let (mut nbt, mut packed, mut ends) = (Vec::new(), Vec::new(), Vec::new());
        for batch in regions.flat_map(|region| region.chunks(size)) {
            packed.clear();
            ends.clear();
            for &(chunk, held) in batch {
                nbt.clear();
                self.encode(chunk, held, now, worlds, &mut nbt)?;
                self.regions
                    .pack(&nbt, self.regions.compression(), &mut packed);
                ends.push(packed.len());
            }
            let starts = std::iter::once(0).chain(ends.iter().copied());
            let batch: Vec<ChunkData<'_>> = batch
                .iter()
                .zip(starts.zip(&ends))
                .map(|((c, _), (start, &end))| {
                    let data = packed.get(start..end).unwrap_or_default();
                    (c.pos.x, c.pos.z, data)
                })
                .collect();
            self.regions
                .write_packed(&batch, self.regions.compression(), now)
                .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    /// Writes the NBT of a chunk to `out`, and its entities and points of interest to their
    /// files.
    fn encode(
        &self,
        chunk: &Chunk,
        held: &Held,
        now: u32,
        worlds: &SaveWorlds,
        out: &mut Vec<u8>,
    ) -> Result<(), String> {
        let edit = |head: &mut NbtCompound| {
            lock(&self.blending).add_to(chunk.pos, head);
            if head.get("blending_data").is_some() {
                self.old_regions.add(chunk.pos);
            }
            let version = self.codec.data_version;
            let points = points_in(chunk, &self.codec.registries.blocks, |_| true);
            // Before the entities leave for their own file.
            worlds.to_dimensions(head);
            self.sidecars.split(chunk.pos, version, head, &points, now)
        };
        self.codec
            .encode_into(chunk, held, worlds, edit, out)
            .map_err(|e| e.to_string())
    }
}
