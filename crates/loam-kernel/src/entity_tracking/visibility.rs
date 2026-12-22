//! Who sees what: vanilla's `ChunkMap.TrackedEntity.updatePlayer`.
//!
//! Each tick the watchers are filed under the squares of [`BUCKET_BLOCKS`]
//! that they can see into, so an entity is only tested against the watchers
//! near it.

use super::input::Watcher;

/// The edge of a square in the watcher index.
const BUCKET_BLOCKS: f64 = 128.0;

/// Blocks in a chunk.
const CHUNK_BLOCKS: f64 = 16.0;

/// The distance in blocks up to which an entity of `chunks` tracking range is
/// shown, before the watcher's view distance. `percent` is vanilla's
/// `entity-broadcast-range-percentage`.
pub(super) fn reach(chunks: u16, percent: u32) -> f64 {
    let blocks = u64::from(chunks) * 16;
    // Vanilla scales in integers.
    let scaled = blocks * u64::from(percent) / 100;
    f64::from(u32::try_from(scaled).unwrap_or(u32::MAX))
}

/// The chunk column of a block coordinate.
fn chunk(v: f64) -> f64 {
    (v / CHUNK_BLOCKS).floor()
}

/// Whether the watcher sees an entity at `position` that reaches `reach`
/// blocks. The distance is horizontal.
///
/// ponytail: vanilla also waits until the entity's chunk has been sent to the
/// player; the wiring must hold back spawns for chunks still queued.
pub(super) fn sees(watcher: &Watcher, position: [f64; 3], reach: f64) -> bool {
    let view = f64::from(watcher.view_distance);
    let limit = reach.min(view * CHUNK_BLOCKS);
    let [x, _, z] = position;
    let [wx, _, wz] = watcher.position;
    let (dx, dz) = (wx - x, wz - z);
    if dx * dx + dz * dz > limit * limit {
        return false;
    }
    // `ChunkTrackingView.isWithinDistance`, with its ring of neighbours.
    let cx = ((chunk(x) - chunk(wx)).abs() - 2.0).max(0.0);
    let cz = ((chunk(z) - chunk(wz)).abs() - 2.0).max(0.0);
    cx * cx + cz * cz < view * view
}

/// The square that holds a block position.
#[allow(
    clippy::cast_possible_truncation,
    reason = "the value is clamped to the range of i32 first"
)]
fn bucket(x: f64, z: f64) -> [i32; 2] {
    let at = |v: f64| {
        (v / BUCKET_BLOCKS)
            .floor()
            .clamp(f64::from(i32::MIN), f64::from(i32::MAX)) as i32
    };
    [at(x), at(z)]
}

/// The watchers of each square, rebuilt every tick in a reused buffer.
#[derive(Debug, Default)]
pub(super) struct Index {
    /// Square and index of the watcher, sorted.
    filed: Vec<([i32; 2], u32)>,
}

impl Index {
    /// Files each watcher under the squares that its sight touches; `widest`
    /// is the largest reach of any entity. A watcher whose ID does not rise,
    /// or whose position is not finite, is left out.
    pub(super) fn build(&mut self, watchers: &[Watcher], widest: f64) {
        self.filed.clear();
        let mut last = None;
        for (index, watcher) in (0u32..).zip(watchers) {
            let finite = watcher.position.iter().all(|v| v.is_finite());
            if !finite || last.is_some_and(|l| l >= watcher.id) {
                continue;
            }
            last = Some(watcher.id);
            let by = widest.min(f64::from(watcher.view_distance) * CHUNK_BLOCKS);
            let [x, _, z] = watcher.position;
            let (low, high) = (bucket(x - by, z - by), bucket(x + by, z + by));
            for bx in low[0]..=high[0] {
                for bz in low[1]..=high[1] {
                    self.filed.push(([bx, bz], index));
                }
            }
        }
        self.filed.sort_unstable();
    }

    /// The indexes of the watchers that may see `position`, rising.
    pub(super) fn near(&self, position: [f64; 3]) -> impl Iterator<Item = u32> {
        let key = bucket(position[0], position[2]);
        let start = self.filed.partition_point(|f| f.0 < key);
        self.filed
            .iter()
            .skip(start)
            .take_while(move |f| f.0 == key)
            .map(|f| f.1)
    }
}
