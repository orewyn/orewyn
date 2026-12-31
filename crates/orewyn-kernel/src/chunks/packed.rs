//! Chunks that leave memory and are held packed
//! ([ADR-3367](../../../../docs/adr/ADR-3367-decorated-chunks-are-held-packed-when-they-leave.md)).
//! A writing step runs once for each chunk, so where no storage takes a chunk that one ran for,
//! the world keeps it. It is packed beside the ticks, and stays loaded until that is done.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, PoisonError};

use orewyn_shared::world::{Chunk, ChunkPos, Status};

use super::world::WorldChunks;
use crate::kernel::tick::pool::Pool;
use crate::model::packed_chunk::PackedChunk;

/// The chunks that are held packed. A clone is cheap, for what reads them beside the ticks.
pub(super) type Held = imbl::OrdMap<ChunkPos, Arc<PackedChunk>>;

type Packed = Result<PackedChunk, String>;

/// A chunk that is being packed.
struct Packing {
    /// The number of the ask, so that the answer to an older one is not taken.
    ask: u64,
    /// The chunk as the world had it then. A write makes a new one.
    from: Arc<Chunk>,
    /// The `leaves_at` that it was due at. A player near it since then moves this.
    leaves_at: u64,
    /// What is being packed, kept in a replay, which packs in the tick that applies it.
    kept: Option<Box<Chunk>>,
}

/// Packs these chunks on the pool and waits for them.
fn pack_all(pool: &Pool, chunks: Vec<(ChunkPos, u64, Chunk)>) -> Vec<(ChunkPos, u64, Packed)> {
    let mut jobs: Vec<_> = chunks
        .into_iter()
        .map(|(pos, ask, chunk)| (pos, ask, Some(chunk), None))
        .collect();
    pool.map(&mut jobs, |(_, _, chunk, packed)| {
        *packed = chunk.take().map(PackedChunk::new);
    });
    jobs.into_iter()
        .filter_map(|(pos, ask, _, packed)| Some((pos, ask, packed?)))
        .collect()
}

/// The held chunks of one world, and those on the way there.
#[derive(Default)]
pub(super) struct Away {
    pub held: Held,
    out: BTreeMap<ChunkPos, Packing>,
    asks: u64,
    finished: Arc<Mutex<Vec<(ChunkPos, u64, Packed)>>>,
    /// What is packed and may leave in this tick.
    ready: BTreeMap<ChunkPos, (Arc<Chunk>, u64, PackedChunk)>,
    /// In a replay: what the next tick takes in.
    script: Option<Vec<ChunkPos>>,
    replaying: bool,
}

impl Away {
    /// Makes the next tick take in these, whatever the threads do.
    pub(super) fn follow(&mut self, packed: Vec<(i32, i32)>) {
        self.script = Some(packed.into_iter().map(|(x, z)| ChunkPos { x, z }).collect());
        self.replaying = true;
    }
}

impl WorldChunks {
    /// Whether this chunk is held packed when it leaves: a writing step ran for it, and no
    /// storage takes it.
    fn is_held(&self, pos: ChunkPos) -> bool {
        let unstored = self.never_saves() || self.providers.storage.is_none();
        let entry = self.entries.get(&pos);
        unstored && entry.is_some_and(|e| e.decorated && e.chunk.is_some())
    }

    /// Takes in what has been packed. When that is done depends on the clock, so a recording
    /// notes what each tick took in, and its replay packs that in the tick.
    pub(super) fn take_packed(&mut self, pool: &Pool) {
        let done = if let Some(script) = self.away.script.take() {
            self.pack_kept(pool, script)
        } else {
            let finished = self.away.finished.lock();
            let mut finished = finished.unwrap_or_else(PoisonError::into_inner);
            std::mem::take(&mut *finished)
        };
        self.take_in_packed(done);
    }

    /// The chunks that the recording took in, packed in this tick of its replay.
    fn pack_kept(&mut self, pool: &Pool, script: Vec<ChunkPos>) -> Vec<(ChunkPos, u64, Packed)> {
        let kept = script.into_iter().filter_map(|pos| {
            let out = self.away.out.get_mut(&pos)?;
            Some((pos, out.ask, *out.kept.take()?))
        });
        pack_all(pool, kept.collect())
    }

    fn take_in_packed(&mut self, mut done: Vec<(ChunkPos, u64, Packed)>) {
        done.sort_unstable_by_key(|(pos, ..)| *pos);
        for (pos, ask, packed) in done {
            if self.away.out.get(&pos).is_none_or(|out| out.ask != ask) {
                continue;
            }
            let Some(out) = self.away.out.remove(&pos) else {
                continue;
            };
            self.flights.log.packed.push((pos.x, pos.z));
            match packed {
                Ok(packed) => {
                    let ready = (out.from, out.leaves_at, packed);
                    self.away.ready.insert(pos, ready);
                }
                Err(why) => self.not_packed(pos, &why),
            }
        }
    }

    fn not_packed(&self, pos: ChunkPos, why: &str) {
        tracing::error!(
            minecraft.world.id = %self.ctx.world,
            minecraft.world.chunk.position = ?pos,
            exception.message = %why,
            "a chunk was not packed"
        );
    }

    /// Puts the packed form of each of the chunks `gone` that is to be held in its place, and
    /// returns the chunks that can leave in this tick. One that is not packed yet stays.
    pub(super) fn pack_leaving(&mut self, pool: &Pool, gone: Vec<ChunkPos>) -> Vec<ChunkPos> {
        let (hold, mut leave): (Vec<ChunkPos>, Vec<ChunkPos>) =
            gone.into_iter().partition(|p| self.is_held(*p));
        if self.settings.beside_ticks {
            for pos in hold {
                if self.put_away(pos) {
                    leave.push(pos);
                } else {
                    self.ask_to_pack(pool, pos);
                    self.leaving.insert((self.tick + 1, pos));
                }
            }
        } else {
            leave.extend(self.pack_now(pool, hold));
        }
        // What did not leave now has changed or is wanted again.
        self.away.ready.clear();
        leave.sort_unstable();
        leave
    }

    fn pack_now(&mut self, pool: &Pool, hold: Vec<ChunkPos>) -> Vec<ChunkPos> {
        let chunks = hold
            .into_iter()
            .filter_map(|pos| Some((pos, 0, self.to_pack(pos)?)));
        let mut leave = Vec::new();
        for (pos, _, packed) in pack_all(pool, chunks.collect()) {
            match packed {
                Ok(packed) => {
                    self.away.held.insert(pos, Arc::new(packed));
                    leave.push(pos);
                }
                Err(why) => self.not_packed(pos, &why),
            }
        }
        leave
    }

    /// The chunk as a save would write it.
    fn to_pack(&self, pos: ChunkPos) -> Option<Chunk> {
        let chunk = self.entries.get(&pos)?.chunk.as_ref()?;
        Some(self.to_save(pos, chunk))
    }

    /// Holds the packed form of `pos`, if it is ready and still says what the chunk is.
    fn put_away(&mut self, pos: ChunkPos) -> bool {
        let Some((from, leaves_at, packed)) = self.away.ready.remove(&pos) else {
            return false;
        };
        let now = self.entries.get(&pos).is_some_and(|e| {
            e.leaves_at == leaves_at && e.chunk.as_ref().is_some_and(|c| Arc::ptr_eq(c, &from))
        });
        if now {
            self.away.held.insert(pos, Arc::new(packed));
        }
        now
    }

    /// Hands `pos` to the threads beside the ticks, unless it is out as it is now.
    fn ask_to_pack(&mut self, pool: &Pool, pos: ChunkPos) {
        let Some(e) = self.entries.get(&pos) else {
            return;
        };
        let (Some(from), leaves_at) = (e.chunk.clone(), e.leaves_at) else {
            return;
        };
        let out = self.away.out.get(&pos);
        if out.is_some_and(|o| o.leaves_at == leaves_at && Arc::ptr_eq(&o.from, &from)) {
            return;
        }
        let chunk = self.to_save(pos, &from);
        self.away.asks += 1;
        let ask = self.away.asks;
        let mut packing = Packing {
            ask,
            from,
            leaves_at,
            kept: None,
        };
        if self.away.replaying {
            packing.kept = Some(Box::new(chunk));
        } else {
            let finished = Arc::downgrade(&self.away.finished);
            pool.beside(move || {
                let Some(finished) = finished.upgrade() else {
                    return;
                };
                let packed = PackedChunk::new(chunk);
                let mut finished = finished.lock().unwrap_or_else(PoisonError::into_inner);
                finished.push((pos, ask, packed));
            });
        }
        self.away.out.insert(pos, packing);
    }

    /// The held chunk at `pos` if it had reached `full`.
    pub(super) fn held_full(&self, pos: ChunkPos) -> Option<&Arc<PackedChunk>> {
        let held = self.away.held.get(&pos)?;
        (held.status() == Status::Full).then_some(held)
    }
}
