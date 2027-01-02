//! The fixed seeds and chunk sets, so every machine records the same chunks.

use anyhow::{Context, Result};

/// The reference seeds.
pub const SEEDS: [i64; 3] = [12_345, -7_788_990_011, 424_242_424_242];

/// A square of chunks that is forced to load at once (at most 16 by 16, as one
/// `forceload` command does at most 256 chunks).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Batch {
    /// The corner with the smallest coordinates, in chunks.
    pub min: (i32, i32),
    /// The opposite corner, inclusive.
    pub max: (i32, i32),
}

impl Batch {
    /// Every chunk of the batch.
    pub fn chunks(&self) -> impl Iterator<Item = (i32, i32)> + use<> {
        let (min, max) = (self.min, self.max);
        (min.1..=max.1).flat_map(move |z| (min.0..=max.0).map(move |x| (x, z)))
    }
}

/// The chunks to record for a seed: the area around spawn, then chunks spread
/// up to 100,000 blocks away. `quick` is a small set for trying the recorder.
pub fn batches(seed: i64, spawn_chunk: (i32, i32), quick: bool) -> Vec<Batch> {
    let (side, far) = if quick { (8, 2) } else { (32, 64) };
    let mut out = Vec::new();
    let half = side / 2;
    for bz in (0..side).step_by(16) {
        for bx in (0..side).step_by(16) {
            let min = (spawn_chunk.0 - half + bx, spawn_chunk.1 - half + bz);
            let last = 16.min(side) - 1;
            out.push(Batch {
                min,
                max: (min.0 + last, min.1 + last),
            });
        }
    }
    let mut state = seed.cast_unsigned() ^ 0x0005_DEEC_E66D;
    // 100,000 blocks are 6,250 chunks.
    for _ in 0..far {
        let x = split_mix(&mut state) % 12_501;
        let z = split_mix(&mut state) % 12_501;
        let at = (
            i32::try_from(x).unwrap_or(0) - 6_250,
            i32::try_from(z).unwrap_or(0) - 6_250,
        );
        out.push(Batch { min: at, max: at });
    }
    out
}

/// The squares of 8 by 8 chunks that `--places` names by their smallest corners, as
/// `x,z;x,z`: terrain to measure on, in place of the usual chunks.
pub fn places(text: &str) -> Result<Vec<Batch>> {
    let corner = |pair: &str| {
        let (x, z) = pair.split_once(',')?;
        let (x, z): (i32, i32) = (x.parse().ok()?, z.parse().ok()?);
        Some(Batch {
            min: (x, z),
            max: (x.checked_add(7)?, z.checked_add(7)?),
        })
    };
    let square = |pair| corner(pair).with_context(|| format!("{pair:?} is not a chunk `x,z`"));
    text.split(';').map(square).collect()
}

/// `SplitMix64`: a fixed, portable sequence.
fn split_mix(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_full_set_is_32_by_32_and_64_far_chunks() {
        let b = batches(SEEDS[0], (6, -2), false);
        assert_eq!(b.len(), 4 + 64);
        let near: usize = b.iter().take(4).map(|b| b.chunks().count()).sum();
        assert_eq!(near, 1024);
        assert_eq!(b[0].min, (-10, -18));
        assert_eq!(b[3].max, (21, 13));
        for far in &b[4..] {
            assert_eq!(far.min, far.max);
            assert!(far.min.0.abs() <= 6_250 && far.min.1.abs() <= 6_250);
        }
    }

    #[test]
    fn a_place_is_a_square_of_8_by_8_chunks() {
        let squares = places("0,0;150,-20").unwrap_or_default();
        let corners: Vec<_> = squares.iter().map(|b| (b.min, b.max)).collect();
        assert_eq!(corners, [((0, 0), (7, 7)), ((150, -20), (157, -13))]);
        assert!(places("150").is_err());
    }

    #[test]
    fn the_set_is_the_same_every_time() {
        assert_eq!(batches(7, (0, 0), false), batches(7, (0, 0), false));
        assert_ne!(batches(7, (0, 0), false)[4], batches(8, (0, 0), false)[4]);
        assert_eq!(batches(7, (0, 0), true).len(), 3);
    }
}
