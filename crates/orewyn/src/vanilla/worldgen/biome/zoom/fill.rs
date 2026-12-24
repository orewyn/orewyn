//! The block biomes of a whole chunk section at once: the answers of [`ChunkBiomes::biome`],
//! computed for each group of blocks that share their eight noise biomes.

use crate::vanilla::worldgen::math::java;
use std::ops::Range;

use super::ChunkBiomes;

/// The blocks of one axis that share a parent quart, and that quart.
#[derive(Clone)]
struct Group {
    /// The parent quart, relative to the table.
    parent: i32,
    /// The blocks, as offsets from the lowest block of the section.
    blocks: Range<i32>,
}

/// The groups of the 16 blocks from `low` along one axis. A block's parent is the quart of
/// the block two below it, so the first and last groups are half groups.
fn groups(low: i32, min_quart: i32) -> impl Iterator<Item = Group> + Clone {
    (((low - 2) >> 2)..=((low + 13) >> 2)).map(move |quart| Group {
        parent: quart - min_quart,
        blocks: ((quart << 2) + 2 - low).max(0)..((quart << 2) + 6 - low).min(16),
    })
}

/// The squared jittered distances of one group: for each of its eight corners, each axis
/// and each of the four positions of a block inside a quart.
type Squares = [[[f64; 4]; 3]; 8];

impl ChunkBiomes {
    /// The eight table indices around a parent quart, in the order `biome` tries them.
    fn corners(&self, parent: [i32; 3]) -> [usize; 8] {
        let mut out = [0; 8];
        for (i, slot) in (0..).zip(&mut out) {
            let at = |bit: i32, a: usize| parent[a] + i32::from(i & bit != 0);
            *slot = self.index(at(4, 0), at(2, 1), at(1, 2));
        }
        out
    }

    fn squares(&self, corners: &[usize; 8]) -> Squares {
        let mut out = [[[0.0; 4]; 3]; 8];
        for (i, (corner, table)) in (0..).zip(corners.iter().zip(&mut out)) {
            let jitter = self.fiddle[*corner];
            for (a, bit) in [4, 2, 1].into_iter().enumerate() {
                for (f, slot) in (0..).zip(&mut table[a]) {
                    let fract = f64::from(f) / 4.0;
                    let distance = if i & bit == 0 { fract } else { fract - 1.0 };
                    let d = distance + jitter[a];
                    *slot = d * d;
                }
            }
        }
        out
    }

    /// Writes, for every block of the chunk section whose lowest block is at `y0` (a section
    /// that the table [`covers`](Self::covers)), the value
    /// of its biome into `out`, in the block order of a section (`y`, then `z`, then `x`).
    /// `values` holds a value for each noise biome of [`Self::noise_biomes`], in its order;
    /// the block at an index gets the value of the noise biome that [`Self::biome`] picks.
    pub fn fill_section<T: Copy + PartialEq>(&self, y0: i32, values: &[T], out: &mut [T]) {
        let (x0, z0) = ((self.min_quart[0] + 1) << 2, (self.min_quart[2] + 1) << 2);
        let xs = groups(x0, self.min_quart[0]);
        let zs = groups(z0, self.min_quart[2]);
        for gy in groups(y0, self.min_quart[1]) {
            for gz in zs.clone() {
                for gx in xs.clone() {
                    let corners = self.corners([gx.parent, gy.parent, gz.parent]);
                    let picks = corners.map(|c| values[c]);
                    if picks.iter().all(|p| *p == picks[0]) {
                        each_block(&gx, &gy, &gz, |i, _| out[i] = picks[0]);
                    } else {
                        let squares = self.squares(&corners);
                        each_block(&gx, &gy, &gz, |i, fract| {
                            out[i] = picks[nearest(&squares, fract)];
                        });
                    }
                }
            }
        }
    }

    /// Whether the table holds the whole chunk section whose lowest block is at `y0`, which
    /// [`Self::fill_section`] needs.
    #[must_use]
    pub fn covers(&self, y0: i32) -> bool {
        y0 >= self.min_y && y0 + 15 <= self.max_y
    }

    /// The noise biomes around the chunk, in the order that [`Self::fill_section`] reads.
    #[must_use]
    pub fn noise_biomes(&self) -> &[std::sync::Arc<str>] {
        &self.noise
    }
}

/// The corner with the smallest distance; the first one wins a tie, as in `biome`.
fn nearest(squares: &Squares, fract: [usize; 3]) -> usize {
    let (mut best, mut min_distance) = (0, f64::INFINITY);
    for (i, s) in squares.iter().enumerate() {
        let next = s[0][fract[0]] + s[1][fract[1]] + s[2][fract[2]];
        if min_distance > next {
            best = i;
            min_distance = next;
        }
    }
    best
}

/// Calls `f` with the section index of each block of a group and its position in its quart.
fn each_block(gx: &Group, gy: &Group, gz: &Group, mut f: impl FnMut(usize, [usize; 3])) {
    // A block two above the start of its parent quart has position 0.
    let fract = |block: i32| java::index((block - 2) & 3);
    for y in gy.blocks.clone() {
        for z in gz.blocks.clone() {
            for x in gx.blocks.clone() {
                let index = java::index((y << 8) | (z << 4) | x);
                f(index, [fract(x), fract(y), fract(z)]);
            }
        }
    }
}
