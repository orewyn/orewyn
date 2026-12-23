//! How many blocks of each reference chunk may still differ, while features are incomplete
//! ([ADR 0212](../../../../../docs/adr/0212-features-parity-is-a-ratchet.md)). `baseline.txt` has
//! a line `dimension seed x z blocks` for each chunk that differed when it was last written; write
//! it again from the `baseline` lines of a run with
//! `LOAM_PARITY_ALL=1 LOAM_PARITY_BASELINE=1`.

use std::collections::BTreeMap;

const RECORDED: &str = include_str!("baseline.txt");

/// Blocks above the recorded count (besides a tenth of it) that a chunk may differ by: another
/// recording loads the chunks in another order, which changes a few blocks.
const SLACK: usize = 64;

pub struct Baseline {
    dimension: &'static str,
    counts: BTreeMap<(i64, i32, i32), usize>,
    strict: bool,
    print: bool,
    over: Vec<String>,
}

impl Baseline {
    pub fn load(dimension: &'static str) -> Self {
        let counts = RECORDED
            .lines()
            .filter(|l| !l.starts_with('#'))
            .filter_map(|l| l.strip_prefix(dimension)?.strip_prefix(' '))
            .map(|l| {
                let n: Vec<i64> = l.split(' ').map(|w| w.parse().unwrap()).collect();
                let at = |i: usize| i32::try_from(n[i]).unwrap();
                ((n[0], at(1), at(2)), usize::try_from(n[3]).unwrap())
            })
            .collect();
        Self {
            dimension,
            counts,
            // The acceptance check of the milestone: no block may differ.
            strict: std::env::var_os("LOAM_PARITY_STRICT").is_some(),
            print: std::env::var_os("LOAM_PARITY_BASELINE").is_some(),
            over: Vec::new(),
        }
    }

    pub fn check(&mut self, seed: i64, (x, z): (i32, i32), blocks: usize) {
        let dimension = self.dimension;
        if self.print && blocks > 0 {
            eprintln!("baseline {dimension} {seed} {x} {z} {blocks}");
        }
        let recorded = self.counts.get(&(seed, x, z)).copied().unwrap_or(0);
        // The Nether and the End are exact: nothing of them may differ.
        let allowed = if self.strict || dimension != "overworld" {
            0
        } else {
            recorded + recorded / 10 + SLACK
        };
        if blocks > allowed {
            self.over.push(format!(
                "{dimension} seed {seed} chunk ({x}, {z}): {blocks} blocks differ, {allowed} allowed"
            ));
        }
    }

    pub fn assert(&self) {
        assert!(self.over.is_empty(), "{}", self.over.join("\n"));
    }
}
