//! Copies a world from one storage provider to another through the chunk model. A new format
//! adds a provider and no converter code.

use crate::model::world_storage::WorldStorage;
use std::collections::BTreeMap;
use std::sync::mpsc::sync_channel;

use orewyn_shared::world::{Chunk, ChunkPos};

/// Region batches that the reader may hold ahead of the writer. It bounds the memory.
const AHEAD: usize = 2;

/// Why a conversion stopped.
#[derive(Debug, thiserror::Error)]
pub enum ConvertError {
    /// The source failed.
    #[error("reading the source: {0}")]
    Source(String),
    /// The target failed.
    #[error("writing the target: {0}")]
    Target(String),
}

/// How far a conversion has come.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Progress {
    /// Chunks written or skipped so far.
    pub done: usize,
    /// Chunks in the source.
    pub total: usize,
}

/// What a conversion did.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ConvertReport {
    /// Chunks written to the target.
    pub written: usize,
    /// Chunks that the target already had, from an earlier run.
    pub skipped: usize,
    /// What the target cannot hold, with the number of chunks that had it.
    pub lost: BTreeMap<&'static str, usize>,
    /// What the source holds outside its chunks, which is not carried over.
    pub unconverted: Vec<&'static str>,
}

/// Copies every chunk of `from` in the open `world` of `source` to the open `world` of `target`.
/// Chunks that the target has already are skipped, so a run that stopped can be run again.
/// `progress` is called after each batch.
///
/// One thread reads while this one writes, a region at a time.
///
/// # Errors
///
/// Fails when a provider cannot list, read or write.
pub fn convert(
    source: &dyn WorldStorage,
    target: &dyn WorldStorage,
    world: &str,
    mut progress: impl FnMut(Progress),
) -> Result<ConvertReport, ConvertError> {
    let mut positions = source.chunks(world).map_err(ConvertError::Source)?;
    positions.sort_unstable_by_key(|p| (region(*p), *p));
    let total = positions.len();
    let mut report = ConvertReport {
        unconverted: source.unconverted(world),
        ..ConvertReport::default()
    };
    let mut pending: Vec<Chunk> = Vec::new();
    std::thread::scope(|scope| {
        let (send, receive) = sync_channel(AHEAD);
        scope.spawn(move || {
            for group in positions.chunk_by(|a, b| region(*a) == region(*b)) {
                let read = read_missing(source, target, world, group);
                let failed = read.is_err();
                // The writer stopped: nothing is left to do.
                if send.send(read).is_err() || failed {
                    break;
                }
            }
        });
        for batch in receive {
            let (chunks, skipped) = batch?;
            report.skipped += skipped;
            write(target, world, chunks, &mut pending, &mut report)?;
            progress(Progress {
                done: report.written + report.skipped,
                total,
            });
        }
        Ok::<_, ConvertError>(())
    })?;
    if !pending.is_empty() {
        target.save(world, &pending).map_err(ConvertError::Target)?;
    }
    Ok(report)
}

/// Takes in one batch that was read: counts it and saves it, unless the target saves a world
/// whole, which leaves it in `pending`.
fn write(
    target: &dyn WorldStorage,
    world: &str,
    chunks: Vec<Chunk>,
    pending: &mut Vec<Chunk>,
    report: &mut ConvertReport,
) -> Result<(), ConvertError> {
    for chunk in &chunks {
        for what in target.losses(chunk) {
            *report.lost.entry(what).or_default() += 1;
        }
    }
    report.written += chunks.len();
    pending.extend(chunks);
    if !target.saves_whole() {
        target.save(world, pending).map_err(ConvertError::Target)?;
        pending.clear();
    }
    Ok(())
}

/// The chunks of `group` that the target does not have, and how many it has.
fn read_missing(
    source: &dyn WorldStorage,
    target: &dyn WorldStorage,
    world: &str,
    group: &[ChunkPos],
) -> Result<(Vec<Chunk>, usize), ConvertError> {
    let have = target.load(world, group).map_err(ConvertError::Target)?;
    let missing: Vec<ChunkPos> = group
        .iter()
        .zip(&have)
        .filter_map(|(p, c)| c.is_none().then_some(*p))
        .collect();
    let chunks = source.load(world, &missing).map_err(ConvertError::Source)?;
    Ok((
        chunks.into_iter().flatten().collect(),
        group.len() - missing.len(),
    ))
}

const fn region(p: ChunkPos) -> (i32, i32) {
    (p.x >> 5, p.z >> 5)
}

#[cfg(test)]
mod tests;
