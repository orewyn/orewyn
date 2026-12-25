//! One Linear region file (`r.<x>.<z>.linear`). An open region keeps its compressed buckets
//! in memory, packs again only the buckets that changed, and writes the file whole to a
//! temporary file that is renamed, so a crash leaves the old file or the new one.

mod bucket;
mod layout;

use std::fs::File;
use std::io::Read as _;
use std::path::{Path, PathBuf};

use crate::storage::anvil::compression::Compression;
use crate::storage::anvil::container::{RegionContainer, RegionFormat};
use crate::storage::anvil::error::AnvilError;
use crate::storage::anvil::region::{ChunkData, REGION_CHUNKS};
use bucket::{MAX_REGION, Record};
use layout::{CHUNKS, Layout};

/// An open Linear region file.
#[derive(Debug)]
pub struct LinearRegion {
    path: PathBuf,
    region: (i32, i32),
    layout: Layout,
    /// The bucket that was unpacked last: neighbouring chunks share it.
    cached: Option<(usize, Vec<Record>)>,
    /// Which chunks are stored, once every bucket has been looked at.
    stored: Option<Vec<bool>>,
}

impl LinearRegion {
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
            .and_then(|n| RegionFormat::Linear.region_key(&n.to_string_lossy()))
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
            layout,
            cached: None,
            stored: None,
        })
    }

    fn unpack(&self, bucket: usize) -> Result<Vec<Record>, AnvilError> {
        let packed = self
            .layout
            .buckets
            .get(bucket)
            .map_or(&[][..], Vec::as_slice);
        bucket::unpack(packed, self.layout.slots()).map_err(|e| corrupt(&self.path, e))
    }

    fn stored(&mut self) -> Result<&mut Vec<bool>, AnvilError> {
        if self.stored.is_none() {
            let mut stored = vec![false; CHUNKS];
            // One bucket at a time: a damaged file cannot make all of them be in memory.
            for bucket in 0..self.layout.buckets.len() {
                let records = self.unpack(bucket)?;
                for (index, flag) in stored.iter_mut().enumerate() {
                    let (b, slot) = self.layout.place(index);
                    if b == bucket {
                        *flag = records.get(slot).is_some_and(|r| !r.nbt.is_empty());
                    }
                }
            }
            self.stored = Some(stored);
        }
        Ok(self.stored.get_or_insert_default())
    }

    /// Puts records at table indexes and writes the file. Nothing changes if it fails.
    fn replace(&mut self, changes: Vec<(usize, Record)>) -> Result<(), AnvilError> {
        let mut layout = self.layout.clone();
        let mut stored = self.stored()?.clone();
        let mut buckets = std::collections::BTreeMap::new();
        let mut newest = 0;
        for (index, record) in changes {
            let (b, slot) = layout.place(index);
            let records = match buckets.entry(b) {
                std::collections::btree_map::Entry::Occupied(e) => e.into_mut(),
                std::collections::btree_map::Entry::Vacant(e) => e.insert(self.unpack(b)?),
            };
            newest = newest.max(record.timestamp);
            if let Some(flag) = stored.get_mut(index) {
                *flag = !record.nbt.is_empty();
            }
            if let Some(target) = records.get_mut(slot) {
                *target = record;
            }
        }
        for (b, records) in buckets {
            let packed = bucket::pack(&records).map_err(|e| corrupt(&self.path, e))?;
            if let Some(target) = layout.buckets.get_mut(b) {
                *target = packed;
            }
        }
        // ponytail: the newest timestamp of the header is that of this write, which is the
        // newest unless the clock went back.
        let bytes = layout
            .encode(self.region, newest, &stored)
            .map_err(|e| corrupt(&self.path, e))?;
        crate::storage::file::write_atomic(&self.path, &bytes)
            .map_err(|e| AnvilError::io(&self.path, e))?;
        tracing::debug!(
            file.path = %self.path.display(),
            file.size = bytes.len(),
            "wrote a Linear region"
        );
        self.layout = layout;
        self.stored = Some(stored);
        self.cached = None;
        Ok(())
    }
}

impl RegionContainer for LinearRegion {
    fn chunks(&mut self) -> Result<Vec<(i32, i32)>, AnvilError> {
        let stored = self.stored()?;
        Ok((0..REGION_CHUNKS * REGION_CHUNKS)
            .zip(stored.iter())
            .filter(|(_, stored)| **stored)
            .map(|(i, _)| (i % REGION_CHUNKS, i / REGION_CHUNKS))
            .collect())
    }

    fn read_chunk(&mut self, x: i32, z: i32) -> Result<Option<Vec<u8>>, AnvilError> {
        let (b, slot) = self.layout.place(table_index(x, z)?);
        if self.cached.as_ref().is_none_or(|(at, _)| *at != b) {
            self.cached = Some((b, self.unpack(b)?));
        }
        let record = self.cached.as_ref().and_then(|(_, r)| r.get(slot));
        Ok(record.map(|r| r.nbt.clone()).filter(|n| !n.is_empty()))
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
        if self.stored()?.get(index) != Some(&true) {
            return Ok(());
        }
        self.replace(vec![(index, Record::default())])
    }

    fn held_bytes(&self) -> usize {
        let cached = self.cached.iter().flat_map(|(_, r)| r);
        self.layout.buckets.iter().map(Vec::len).sum::<usize>()
            + cached.map(|r| r.nbt.len()).sum::<usize>()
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
