//! Writing chunks into the region files of a folder, at once or staged.

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;

use orewyn_storage::region::StagedChunk;

use super::open::{Shared, lock};
use super::{Regions, split};
use crate::compression::Compression;
use crate::error::AnvilError;
use crate::region::ChunkData;

/// Changes of region files that are on the way to the disk and that no header names yet. It
/// keeps those files open, so that their sectors are not given out twice. Dropping it gives
/// the sectors back.
#[derive(Debug, Default)]
pub(crate) struct Staged(BTreeMap<(i32, i32), (Shared, Vec<StagedChunk>)>);

impl Staged {
    /// Makes the changes visible, with two syncs for each file.
    pub(crate) fn commit(mut self) -> Result<(), AnvilError> {
        while let Some((_, (file, changes))) = self.0.pop_first() {
            lock(&file).commit(changes)?;
        }
        Ok(())
    }
}

impl Drop for Staged {
    fn drop(&mut self) {
        for (file, changes) in std::mem::take(&mut self.0).into_values() {
            lock(&file).discard(changes);
        }
    }
}

impl Regions {
    /// Writes a chunk: `nbt` is uncompressed named-root NBT.
    ///
    /// # Errors
    ///
    /// Fails if the region file cannot be created or written.
    pub fn write_chunk(
        &self,
        cx: i32,
        cz: i32,
        nbt: &[u8],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        self.write_chunks(&[(cx, cz, nbt)], compression, timestamp)
    }

    /// Writes chunks, with two syncs for each region file that they are in (see
    /// [`RegionFile::write_chunks`]).
    ///
    /// # Errors
    ///
    /// Fails if a region file cannot be created or written.
    pub fn write_chunks(
        &self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        let mut packed = Vec::new();
        let ends: Vec<usize> = chunks
            .iter()
            .map(|(_, _, nbt)| {
                self.pack(nbt, compression, &mut packed);
                packed.len()
            })
            .collect();
        let starts = std::iter::once(0).chain(ends.iter().copied());
        let chunks: Vec<ChunkData<'_>> = chunks
            .iter()
            .zip(starts.zip(&ends))
            .map(|(&(x, z, _), (start, &end))| (x, z, packed.get(start..end).unwrap_or_default()))
            .collect();
        self.write_packed(&chunks, compression, timestamp)
    }

    /// Appends a chunk's NBT to `out` as [`Self::write_packed`] takes it, with no hold on a
    /// file.
    pub(crate) fn pack(&self, nbt: &[u8], compression: Compression, out: &mut Vec<u8>) {
        if self.format.takes_packed {
            compression.compress_into(nbt, out);
        } else {
            out.extend_from_slice(nbt);
        }
    }

    /// [`Self::write_chunks`] for chunks that [`Self::pack`] made.
    pub(crate) fn write_packed(
        &self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        for (key, chunks) in self.by_region(chunks)? {
            let file = self.writable(key)?;
            lock(&file).write_packed(&chunks, compression, timestamp)?;
        }
        Ok(())
    }

    /// [`Self::write_packed`] without the syncs: the chunks are written, and [`Self::commit`]
    /// makes them visible.
    pub(crate) fn stage_packed(
        &self,
        chunks: &[ChunkData<'_>],
        compression: Compression,
        timestamp: u32,
        staged: &mut Staged,
    ) -> Result<(), AnvilError> {
        for (key, chunks) in self.by_region(chunks)? {
            let (file, changes) = match staged.0.entry(key) {
                Entry::Occupied(found) => found.into_mut(),
                Entry::Vacant(free) => free.insert((self.writable(key)?, Vec::new())),
            };
            lock(file).stage_packed(&chunks, compression, timestamp, changes)?;
        }
        Ok(())
    }

    /// [`Self::delete_chunk`] without the syncs, as [`Self::stage_packed`] writes.
    pub(crate) fn stage_delete(
        &self,
        cx: i32,
        cz: i32,
        staged: &mut Staged,
    ) -> Result<(), AnvilError> {
        let (key, x, z) = split(cx, cz);
        let (file, changes) = match staged.0.entry(key) {
            Entry::Occupied(found) => found.into_mut(),
            Entry::Vacant(free) => match self.file(key, false)? {
                Some(file) => free.insert((file, Vec::new())),
                None => return Ok(()),
            },
        };
        lock(file).stage_delete(x, z, changes)
    }

    /// The chunks by the region that they are in, at their positions inside it.
    fn by_region<'a>(
        &self,
        chunks: &[ChunkData<'a>],
    ) -> Result<BTreeMap<(i32, i32), Vec<ChunkData<'a>>>, AnvilError> {
        let mut regions: BTreeMap<(i32, i32), Vec<ChunkData<'a>>> = BTreeMap::new();
        for &(cx, cz, data) in chunks {
            let (key, x, z) = split(cx, cz);
            regions.entry(key).or_default().push((x, z, data));
        }
        if self.read_only {
            return Err(AnvilError::Invalid(
                "no chunk can be written: the world is read-only".into(),
            ));
        }
        if self.create && !self.dir.exists() {
            std::fs::create_dir_all(&self.dir).map_err(|e| AnvilError::io(&self.dir, e))?;
        }
        Ok(regions)
    }

    /// The region file to write into, which is created if it is missing.
    fn writable(&self, key: (i32, i32)) -> Result<Shared, AnvilError> {
        self.file(key, true)?.ok_or_else(|| {
            AnvilError::Invalid(format!(
                "no region file {key:?} and the dimension is read-only"
            ))
        })
    }

    /// Removes a chunk, if stored.
    ///
    /// # Errors
    ///
    /// Fails if the region file cannot be read or written.
    pub fn delete_chunk(&self, cx: i32, cz: i32) -> Result<(), AnvilError> {
        let (key, x, z) = split(cx, cz);
        match self.file(key, false)? {
            Some(file) => lock(&file).delete_chunk(x, z),
            None => Ok(()),
        }
    }
}
