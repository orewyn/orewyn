//! The buckets of an open region that have been unpacked. Each is unpacked once, and all of
//! them together decompress at most one limit of chunk data, whatever the file claims.

use std::collections::BTreeMap;

use super::bucket::{self, Record};

#[derive(Debug)]
pub(super) struct Unpacked {
    /// By bucket: nothing until it is first needed, then its records or why it is bad.
    buckets: Vec<Option<Result<Vec<Record>, String>>>,
    /// The most chunk data that the region may hold.
    limit: usize,
    /// What the buckets not yet unpacked may still decompress to.
    left: usize,
}

impl Unpacked {
    pub(super) fn new(buckets: usize, limit: usize) -> Self {
        Self {
            buckets: vec![None; buckets],
            limit,
            left: limit,
        }
    }

    /// The records of a bucket, unpacked from `packed` on the first call.
    pub(super) fn load(
        &mut self,
        bucket: usize,
        packed: &[u8],
        slots: usize,
    ) -> Result<&[Record], String> {
        let left = &mut self.left;
        self.buckets
            .get_mut(bucket)
            .ok_or("no such bucket")?
            .get_or_insert_with(|| bucket::unpack(packed, slots, left))
            .as_deref()
            .map_err(Clone::clone)
    }

    /// The record of a slot of a bucket that was loaded.
    pub(super) fn record(&self, bucket: usize, slot: usize) -> Option<&Record> {
        self.buckets.get(bucket)?.as_ref()?.as_ref().ok()?.get(slot)
    }

    /// Replaces the records of loaded buckets after `write` succeeds. Refused, with nothing
    /// written, if the region would then be over the limit that reading it has.
    pub(super) fn replace(
        &mut self,
        changed: BTreeMap<usize, Vec<Record>>,
        write: impl FnOnce(&BTreeMap<usize, Vec<Record>>) -> Result<(), String>,
    ) -> Result<(), String> {
        let kept = self
            .buckets
            .iter()
            .enumerate()
            .filter(|(b, _)| !changed.contains_key(b))
            .filter_map(|(_, records)| records.as_ref()?.as_ref().ok())
            .map(|records| size(records))
            .sum::<usize>();
        let total = kept + changed.values().map(|r| size(r)).sum::<usize>();
        let left = self
            .limit
            .checked_sub(total)
            .ok_or("the chunks of the region would be over the size limit")?;
        write(&changed)?;
        for (b, records) in changed {
            if let Some(target) = self.buckets.get_mut(b) {
                *target = Some(Ok(records));
            }
        }
        self.left = left;
        Ok(())
    }

    /// The chunk data kept in memory.
    pub(super) fn held_bytes(&self) -> usize {
        self.buckets
            .iter()
            .filter_map(|records| records.as_ref()?.as_ref().ok())
            .map(|records| size(records))
            .sum()
    }
}

fn size(records: &[Record]) -> usize {
    records.iter().map(|r| r.nbt.len()).sum()
}
