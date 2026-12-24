//! Which 4 KiB sectors of a region file hold chunk data.

/// The free and used sectors of one region file. Sectors 0 and 1 are the header.
#[derive(Debug, Clone)]
pub struct SectorMap {
    used: Vec<bool>,
}

impl SectorMap {
    /// A map with only the two header sectors used.
    pub fn new() -> Self {
        Self {
            used: vec![true, true],
        }
    }

    /// The number of sectors up to the last used one.
    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.used.len()
    }

    /// Marks `count` sectors from `offset` as used.
    pub fn mark(&mut self, offset: usize, count: usize) {
        self.set(offset, count, true);
    }

    /// Marks `count` sectors from `offset` as free.
    pub fn free(&mut self, offset: usize, count: usize) {
        self.set(offset, count, false);
        while self.used.len() > 2 && self.used.last() == Some(&false) {
            self.used.pop();
        }
    }

    fn set(&mut self, offset: usize, count: usize, value: bool) {
        let end = offset.saturating_add(count);
        if self.used.len() < end {
            self.used.resize(end, false);
        }
        for slot in self.used.iter_mut().take(end).skip(offset) {
            *slot = value;
        }
    }

    /// Takes the first run of `count` free sectors, or appends at the end,
    /// and returns its first sector.
    pub fn allocate(&mut self, count: usize) -> usize {
        let mut run_start = 0;
        let mut run = 0;
        for (i, used) in self.used.iter().enumerate() {
            if *used {
                run = 0;
            } else {
                if run == 0 {
                    run_start = i;
                }
                run += 1;
                if run == count {
                    self.mark(run_start, count);
                    return run_start;
                }
            }
        }
        // A free run at the end can be extended.
        let offset = if run > 0 { run_start } else { self.used.len() };
        self.mark(offset, count);
        offset
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use proptest::prelude::*;

    #[test]
    fn first_fit_reuses_a_hole() {
        let mut map = SectorMap::new();
        let a = map.allocate(2);
        let b = map.allocate(3);
        assert_eq!((a, b), (2, 4));
        map.free(a, 2);
        assert_eq!(map.allocate(1), 2);
        assert_eq!(map.allocate(2), 7);
    }

    #[test]
    fn freeing_the_tail_shrinks() {
        let mut map = SectorMap::new();
        let a = map.allocate(4);
        map.free(a, 4);
        assert_eq!(map.len(), 2);
    }

    proptest! {
        /// Whatever is allocated and freed, no two live runs overlap.
        #[test]
        fn allocations_never_overlap(ops in proptest::collection::vec((any::<bool>(), 1usize..6), 1..80)) {
            let mut map = SectorMap::new();
            let mut live: Vec<(usize, usize)> = Vec::new();
            for (allocate, size) in ops {
                if allocate || live.is_empty() {
                    live.push((map.allocate(size), size));
                } else {
                    let (offset, count) = live.remove(size % live.len());
                    map.free(offset, count);
                }
                let mut sorted = live.clone();
                sorted.sort_unstable();
                for pair in sorted.windows(2) {
                    prop_assert!(pair[0].0 + pair[0].1 <= pair[1].0);
                }
                prop_assert!(sorted.iter().all(|(o, _)| *o >= 2));
            }
        }
    }
}
