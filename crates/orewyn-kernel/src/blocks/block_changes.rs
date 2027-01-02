//! The blocks that changed in a tick, kept by chunk: a write costs no search through all the
//! others, and the end of the tick sorts each chunk once.

use std::collections::BTreeMap;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::Pos;

/// A bit for each block of a chunk section.
type Section = [u64; 64];

/// The changed blocks of one chunk.
#[derive(Debug, Default)]
struct Writes {
    /// In the order they came. A block that changed again is here more than once.
    list: Vec<(Pos, u32)>,
    /// Which blocks are in `list`, by the height of their section.
    seen: BTreeMap<i32, Box<Section>>,
    /// How many blocks are in `list`, each counted once.
    distinct: usize,
}

/// The word and the bit of a block within its section.
fn bit_of(pos: Pos) -> (usize, u64) {
    let [x, y, z] = pos.map(|c| c & 15);
    let index = (x << 8 | y << 4 | z).unsigned_abs();
    (
        usize::try_from(index / 64).unwrap_or_default(),
        1 << (index % 64),
    )
}

/// Sorts by position and keeps the last state of each block.
fn settle(list: &mut Vec<(Pos, u32)>) {
    // Stable: the writes of one block stay in the order they came.
    list.sort_by_key(|write| write.0);
    list.dedup_by(|later, kept| {
        let same = later.0 == kept.0;
        if same {
            kept.1 = later.1;
        }
        same
    });
}

impl Writes {
    fn push(&mut self, pos: Pos, state: u32) {
        let (word, bit) = bit_of(pos);
        let section = self
            .seen
            .entry(pos[1] >> 4)
            .or_insert_with(|| Box::new([0; 64]));
        if let Some(word) = section.get_mut(word)
            && *word & bit == 0
        {
            *word |= bit;
            self.distinct += 1;
        }
        self.list.push((pos, state));
        // Blocks that change over and over must not make the list grow without end.
        if self.list.len() > 2 * self.distinct.max(32) {
            settle(&mut self.list);
        }
    }

    fn contains(&self, pos: Pos) -> bool {
        let (word, bit) = bit_of(pos);
        let section = self.seen.get(&(pos[1] >> 4));
        section
            .and_then(|s| s.get(word))
            .is_some_and(|word| word & bit != 0)
    }
}

/// The latest state of each changed block, by chunk.
#[derive(Debug, Default)]
pub(crate) struct BlockChanges(BTreeMap<ChunkPos, Writes>);

impl BlockChanges {
    /// Notes that the block at `pos` holds `state` now.
    pub(crate) fn insert(&mut self, pos: Pos, state: u32) {
        let chunk = ChunkPos::of_block(pos[0], pos[2]);
        self.0.entry(chunk).or_default().push(pos, state);
    }

    /// Whether the block at `pos` has changed.
    pub(crate) fn contains(&self, pos: Pos) -> bool {
        let chunk = ChunkPos::of_block(pos[0], pos[2]);
        self.0
            .get(&chunk)
            .is_some_and(|writes| writes.contains(pos))
    }

    /// Takes in the changes that came after these.
    pub(crate) fn append(&mut self, later: Self) {
        if self.0.is_empty() {
            *self = later;
            return;
        }
        for (pos, state) in later.0.into_values().flat_map(|writes| writes.list) {
            self.insert(pos, state);
        }
    }

    /// Each chunk with its blocks in the order of their positions.
    pub(crate) fn into_chunks(self) -> impl Iterator<Item = (ChunkPos, Vec<(Pos, u32)>)> {
        self.0.into_iter().map(|(chunk, mut writes)| {
            settle(&mut writes.list);
            (chunk, writes.list)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::BlockChanges;

    type Chunks = Vec<([i32; 2], Vec<([i32; 3], u32)>)>;

    fn chunks(changes: BlockChanges) -> Chunks {
        let chunks = changes.into_chunks();
        chunks.map(|(at, blocks)| (at.into(), blocks)).collect()
    }

    #[test]
    fn a_block_that_changed_again_is_sent_once_with_its_last_state_in_order() {
        let mut changes = BlockChanges::default();
        changes.insert([17, 0, 0], 1);
        changes.insert([1, 70, 0], 2);
        changes.insert([1, -1, 0], 3);
        changes.insert([0, 200, 5], 4);
        changes.insert([1, 70, 0], 5);

        assert!(changes.contains([1, 70, 0]));
        assert!(!changes.contains([1, 71, 0]));
        assert!(!changes.contains([17, 70, 0]));
        let first = vec![([0, 200, 5], 4), ([1, -1, 0], 3), ([1, 70, 0], 5)];
        assert_eq!(
            chunks(changes),
            [([0, 0], first), ([1, 0], vec![([17, 0, 0], 1)])]
        );
    }

    #[test]
    fn a_block_that_changes_over_and_over_keeps_the_list_short() {
        let mut changes = BlockChanges::default();
        for state in 0..10_000 {
            changes.insert([-1, 64, -1], state);
        }

        assert!(changes.0.values().all(|writes| writes.list.len() <= 64));
        assert_eq!(chunks(changes), [([-1, -1], vec![([-1, 64, -1], 9_999)])]);
    }

    #[test]
    fn what_is_appended_wins_over_what_was_there() {
        let mut changes = BlockChanges::default();
        changes.insert([0, 0, 0], 1);
        changes.insert([1, 0, 0], 1);
        let mut later = BlockChanges::default();
        later.insert([0, 0, 0], 2);
        later.insert([16, 0, 0], 2);

        changes.append(later);

        assert!(changes.contains([16, 0, 0]));
        let first = vec![([0, 0, 0], 2), ([1, 0, 0], 1)];
        assert_eq!(
            chunks(changes),
            [([0, 0], first), ([1, 0], vec![([16, 0, 0], 2)])]
        );
    }
}
