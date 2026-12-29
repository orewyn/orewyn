//! One Linear region file (`r.<x>.<z>.linear`). An open region keeps its compressed buckets
//! in memory, packs again only the buckets that changed, and writes the file whole to a
//! temporary file that is renamed, so a crash leaves the old file or the new one
//! ([ADR-0251](../../../docs/adr/ADR-0251-linear-region-files.md)).
#![forbid(unsafe_code)]
#![deny(missing_docs)]

mod bucket;
mod layout;
mod unpacked;

use std::collections::BTreeMap;
use std::collections::btree_map::Entry;
use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use bucket::{MAX_REGION, Record};
use layout::{CHUNKS, Layout};
use orewyn_storage::region::{
    Access, ChunkData, Compression, PackedChunk, REGION_CHUNKS, RegionContainer,
    RegionError as AnvilError, RegionFormat, region_key,
};
use unpacked::Unpacked;

/// An open Linear region file.
#[derive(Debug)]
pub struct LinearRegion {
    path: PathBuf,
    region: (i32, i32),
    layout: Layout,
    unpacked: Unpacked,
}

impl LinearRegion {
    /// Linear's `r.<x>.<z>.linear`.
    pub const FORMAT: RegionFormat = RegionFormat {
        extension: "linear",
        rewrites_whole: true,
        takes_packed: false,
        open: open_region,
    };

    /// Opens a region file. With `create`, a missing file is an empty region, which is
    /// written with its first chunk.
    ///
    /// # Errors
    ///
    /// Fails if the file cannot be read, is not a Linear file or has another name than
    /// `r.<x>.<z>.linear`.
    pub fn open(path: &Path, create: bool) -> Result<Self, AnvilError> {
        let region = path
            .file_name()
            .and_then(|n| region_key(&n.to_string_lossy(), Self::FORMAT.extension))
            .ok_or_else(|| {
                AnvilError::Invalid(format!("{} is not named r.<x>.<z>.linear", path.display()))
            })?;
        let layout = match File::open(path) {
            Ok(file) => {
                let mut bytes = Vec::new();
                let limit = u64::try_from(MAX_REGION).unwrap_or(u64::MAX);
                file.take(limit + 1)
                    .read_to_end(&mut bytes)
                    .map_err(|e| AnvilError::io(path, e))?;
                if bytes.len() > MAX_REGION {
                    return Err(corrupt(path, "the file is over the size limit".into()));
                }
                Layout::parse(&bytes).map_err(|e| corrupt(path, e))?
            }
            Err(e) if create && e.kind() == std::io::ErrorKind::NotFound => Layout::empty(),
            Err(e) => return Err(AnvilError::io(path, e)),
        };
        Ok(Self {
            path: path.to_owned(),
            region,
            unpacked: Unpacked::new(layout.buckets.len(), MAX_REGION),
            layout,
        })
    }

    fn load(&mut self, bucket: usize) -> Result<&[Record], AnvilError> {
        let packed = self
            .layout
            .buckets
            .get(bucket)
            .map_or(&[][..], Vec::as_slice);
        self.unpacked
            .load(bucket, packed, self.layout.slots())
            .map_err(|e| corrupt(&self.path, e))
    }

    /// Which chunks of the table are stored: every bucket is looked at.
    fn stored(&mut self) -> Result<Vec<bool>, AnvilError> {
        for bucket in 0..self.layout.buckets.len() {
            self.load(bucket)?;
        }
        Ok((0..CHUNKS)
            .map(|index| {
                let (b, slot) = self.layout.place(index);
                let record = self.unpacked.record(b, slot);
                record.is_some_and(|r| !r.nbt.is_empty())
            })
            .collect())
    }

    /// Puts records at table indexes and writes the file. Nothing changes if it fails.
    fn replace(&mut self, changes: Vec<(usize, Record)>) -> Result<(), AnvilError> {
        let mut stored = self.stored()?;
        let mut buckets = BTreeMap::new();
        let mut newest = 0;
        for (index, record) in changes {
            let (b, slot) = self.layout.place(index);
            let records = match buckets.entry(b) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => e.insert(self.load(b)?.to_vec()),
            };
            newest = newest.max(record.timestamp);
            if let Some(flag) = stored.get_mut(index) {
                *flag = !record.nbt.is_empty();
            }
            if let Some(target) = records.get_mut(slot) {
                *target = record;
            }
        }
        let mut layout = self.layout.clone();
        let (path, region) = (&self.path, self.region);
        self.unpacked
            .replace(buckets, |buckets| {
                for (b, records) in buckets {
                    let packed = bucket::pack(records)?;
                    if let Some(target) = layout.buckets.get_mut(*b) {
                        *target = packed;
                    }
                }
                // ponytail: the newest timestamp of the header is that of this write, which
                // is the newest unless the clock went back.
                let bytes = layout.encode(region, newest, &stored)?;
                orewyn_storage::write_atomic(path, &bytes).map_err(|e| e.to_string())?;
                tracing::debug!(
                    file.path = %path.display(),
                    file.size = bytes.len(),
                    "wrote a Linear region"
                );
                Ok(())
            })
            .map_err(|e| corrupt(&self.path, e))?;
        self.layout = layout;
        Ok(())
    }
}

impl RegionContainer for LinearRegion {
    fn chunks(&mut self) -> Result<Vec<(i32, i32)>, AnvilError> {
        let stored = self.stored()?;
        Ok((0..REGION_CHUNKS * REGION_CHUNKS)
            .zip(stored)
            .filter(|(_, stored)| *stored)
            .map(|(i, _)| (i % REGION_CHUNKS, i / REGION_CHUNKS))
            .collect())
    }

    fn read_packed(&mut self, x: i32, z: i32) -> Result<Option<PackedChunk>, AnvilError> {
        let (b, slot) = self.layout.place(table_index(x, z)?);
        let record = self.load(b)?.get(slot);
        let nbt = record.map(|r| r.nbt.clone()).filter(|n| !n.is_empty());
        Ok(nbt.map(|data| PackedChunk {
            compression: Compression::None,
            data,
        }))
    }

    fn write_chunks(
        &mut self,
        chunks: &[ChunkData<'_>],
        _: Compression,
        timestamp: u32,
    ) -> Result<(), AnvilError> {
        let changes = chunks
            .iter()
            .map(|&(x, z, nbt)| {
                let record = Record {
                    timestamp: u64::from(timestamp),
                    nbt: nbt.to_vec(),
                };
                Ok((table_index(x, z)?, record))
            })
            .collect::<Result<Vec<_>, AnvilError>>()?;
        if changes.is_empty() {
            return Ok(());
        }
        self.replace(changes)
    }

    fn delete_chunk(&mut self, x: i32, z: i32) -> Result<(), AnvilError> {
        let index = table_index(x, z)?;
        let (b, slot) = self.layout.place(index);
        if self.load(b)?.get(slot).is_none_or(|r| r.nbt.is_empty()) {
            return Ok(());
        }
        self.replace(vec![(index, Record::default())])
    }

    // ponytail: unpacked buckets stay until the region closes, so a world with many large
    // regions keeps fewer of them open. Dropping the least used records first would keep more.
    fn held_bytes(&self) -> usize {
        self.layout.buckets.iter().map(Vec::len).sum::<usize>() + self.unpacked.held_bytes()
    }

    fn chunk_name(&self, x: i32, z: i32) -> String {
        let (rx, rz) = self.region;
        format!(
            "{}: chunk ({}, {})",
            self.path.display(),
            rx * REGION_CHUNKS + x,
            rz * REGION_CHUNKS + z
        )
    }
}

fn open_region(path: &Path, access: Access) -> Result<Box<dyn RegionContainer>, AnvilError> {
    // A Linear file is written whole, so opening never writes.
    Ok(Box::new(LinearRegion::open(
        path,
        access == Access::Create,
    )?))
}

fn table_index(x: i32, z: i32) -> Result<usize, AnvilError> {
    let inside = |v| (0..REGION_CHUNKS).contains(&v);
    usize::try_from(x + z * REGION_CHUNKS)
        .ok()
        .filter(|_| inside(x) && inside(z))
        .ok_or_else(|| AnvilError::Invalid(format!("chunk ({x}, {z}) is not in a region")))
}

fn corrupt(path: &Path, reason: String) -> AnvilError {
    AnvilError::corrupt(path.display().to_string(), reason)
}

#[cfg(test)]
mod tests;
