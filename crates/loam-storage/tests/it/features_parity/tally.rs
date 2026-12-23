//! What the differing blocks of a replay add up to, and whether they are allowed.

use std::collections::{BTreeMap, BTreeSet};

use loam_vanilla::worldgen::features::FeatureWorld;
use loam_world::Chunk;

use crate::baseline::Baseline;
use crate::parity::Case;

#[derive(Default)]
pub struct Tally {
    pub spread: usize,
    pub unsupported: BTreeSet<String>,
    blocks: usize,
    /// How often each pair of (generated, recorded) block names differs.
    kinds: BTreeMap<(String, String), usize>,
    /// The differing blocks of each compared chunk, as `(seed, x, z, blocks)`.
    per_chunk: Vec<(i64, i32, i32, usize)>,
}

impl Tally {
    /// Counts the differences of one chunk and prints the first of them.
    pub fn add(
        &mut self,
        case: &Case,
        want: &Chunk,
        world: &FeatureWorld,
        (seed, cx, cz): (i64, i32, i32),
        blocks: &[[i32; 3]],
    ) {
        for (i, &[x, y, z]) in blocks.iter().enumerate() {
            let mine = case.name_of(world.state(x, y, z)).to_owned();
            let theirs = case.name_of(want.block(x, y, z).unwrap()).to_owned();
            if i < 4 {
                eprintln!("  ({x}, {y}, {z}) mine {mine} want {theirs}");
            }
            *self.kinds.entry((mine, theirs)).or_default() += 1;
        }
        if !blocks.is_empty() {
            eprintln!(
                "{} seed {seed} chunk ({cx}, {cz}): {} blocks differ",
                case.name,
                blocks.len()
            );
        }
        self.blocks += blocks.len();
        self.per_chunk.push((seed, cx, cz, blocks.len()));
    }

    #[must_use]
    pub fn merge(mut self, other: Self) -> Self {
        self.spread += other.spread;
        self.blocks += other.blocks;
        self.unsupported.extend(other.unsupported);
        for (kind, n) in other.kinds {
            *self.kinds.entry(kind).or_default() += n;
        }
        self.per_chunk.extend(other.per_chunk);
        self
    }

    /// Prints the report and fails on a chunk that differs by more than the baseline allows.
    pub fn finish(mut self, case: &Case) {
        let mut top: Vec<_> = std::mem::take(&mut self.kinds).into_iter().collect();
        top.sort_by_key(|(_, n)| std::cmp::Reverse(*n));
        for ((mine, theirs), n) in top.iter().take(25) {
            eprintln!("{n:7} {mine} (mine) vs {theirs} (vanilla)");
        }
        let differing = self.per_chunk.iter().filter(|c| c.3 > 0).count();
        eprintln!(
            "{}: {} chunks compared, {} blocks of block ticks ignored, {} blocks differ in {differing} chunks; unsupported feature types: {:?}",
            case.name,
            self.per_chunk.len(),
            self.spread,
            self.blocks,
            self.unsupported
        );
        self.per_chunk.sort_unstable();
        let mut baseline = Baseline::load(case.name);
        for &(seed, x, z, blocks) in &self.per_chunk {
            baseline.check(seed, (x, z), blocks);
        }
        baseline.assert();
    }
}
