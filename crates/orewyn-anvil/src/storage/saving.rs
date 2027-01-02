//! Writing chunks into the region files of an open world. Threads save at the same time:
//! only the reads and writes of each region file take turns.

use std::collections::BTreeMap;

use orewyn_shared::world::Chunk;
use orewyn_shared::world::poi::points_in;

use super::{Open, lock};
use crate::container::RegionFormat;
use crate::dimensions::SaveWorlds;
use crate::model::saving::Held;
use crate::region::ChunkData;
use crate::sidecar::Pending;
use crate::wire::NbtCompound;
use crate::world::Staged;

/// The chunks that are encoded before they are written, so a large save does not hold them all.
const SAVE_BATCH: usize = 64;

/// The region of a chunk.
const fn region(chunk: &Chunk) -> (i32, i32) {
    (chunk.pos.x >> 5, chunk.pos.z >> 5)
}

impl Open {
    /// Writes `chunks` into region files of `format`. A chunk is encoded and compressed into
    /// buffers that the next one reuses.
    pub(super) fn save(
        &self,
        format: RegionFormat,
        now: u32,
        worlds: &SaveWorlds,
        chunks: Vec<(&Chunk, &Held)>,
    ) -> Result<(), String> {
        // By region, so that each file is synced once for all its chunks. Of a chunk that
        // is listed twice, the last one is saved.
        let latest: BTreeMap<_, _> = chunks
            .into_iter()
            .map(|(c, held)| ((region(c), c.pos), (c, held)))
            .collect();
        let chunks: Vec<(&Chunk, &Held)> = latest.into_values().collect();
        // A format that writes a file whole takes all its chunks at once.
        let size = if format.rewrites_whole {
            usize::MAX
        } else {
            SAVE_BATCH
        };
        let (mut nbt, mut packed, mut ends) = (Vec::new(), Vec::new(), Vec::new());
        for in_region in chunks.chunk_by(|(a, _), (b, _)| region(a) == region(b)) {
            let (mut beside, mut terrain) = (Pending::default(), Staged::default());
            for batch in in_region.chunks(size) {
                packed.clear();
                ends.clear();
                for &(chunk, held) in batch {
                    nbt.clear();
                    self.encode(chunk, held, now, worlds, &mut beside, &mut nbt)?;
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
                // Such a format writes at once: what is beside the terrain goes first.
                if format.rewrites_whole {
                    std::mem::take(&mut beside)
                        .commit()
                        .map_err(|e| e.to_string())?;
                }
                self.regions
                    .stage_packed(&batch, self.regions.compression(), now, &mut terrain)
                    .map_err(|e| e.to_string())?;
            }
            beside
                .commit()
                .and_then(|()| terrain.commit())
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
        beside: &mut Pending,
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
            self.sidecars
                .split(chunk.pos, version, head, &points, now, beside)
        };
        self.codec
            .encode_into(chunk, held, worlds, edit, out)
            .map_err(|e| e.to_string())
    }
}
