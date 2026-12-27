//! Which cells of the grid can still pass light to the middle chunk.
//!
//! Light loses at least one level with each step, so a cell with level `v` that is `v` or more
//! steps from the middle chunk adds nothing to it. Eight of the nine chunks of the grid are
//! neighbours, and most of their cells are too far away for most levels. Leaving them dark
//! changes nothing in the middle chunk: every cell on a shortest way from a source to a cell
//! that matters is nearer and brighter, so it matters too.

use crate::vanilla::light::grid::WIDTH;

/// The first and the last column and row of the middle chunk.
const MIDDLE: (usize, usize) = (17, 32);

/// Steps from column or row `v` to the middle chunk.
const fn away(v: usize) -> usize {
    MIDDLE.0.saturating_sub(v) + v.saturating_sub(MIDDLE.1)
}

/// `USEFUL[v][z]`: the cells of row `z` from which light of level `v` reaches the middle chunk.
static USEFUL: [[u64; WIDTH]; 16] = {
    let mut table = [[0u64; WIDTH]; 16];
    let mut level = 1;
    while level < 16 {
        let mut z = 0;
        while z < WIDTH {
            let mut x = 0;
            while x < 64 {
                if away(x) + away(z) < level {
                    table[level][z] |= 1 << x;
                }
                x += 1;
            }
            z += 1;
        }
        level += 1;
    }
    table
};

/// `ROWS[v]`: bit `z` is set if row `z` has a cell in [`USEFUL`].
static ROWS: [u64; 16] = {
    let mut rows = [0u64; 16];
    let mut level = 0;
    while level < 16 {
        let mut z = 0;
        while z < WIDTH {
            if USEFUL[level][z] != 0 {
                rows[level] |= 1 << z;
            }
            z += 1;
        }
        level += 1;
    }
    rows
};

/// The cells of row `z` (of any `y`) that matter when they have `level`.
pub fn useful(level: u8, z: usize) -> u64 {
    USEFUL[usize::from(level & 15)][z]
}

/// The rows, as bits `z`, that hold a cell that matters at `level`.
pub fn useful_rows(level: u8) -> u64 {
    ROWS[usize::from(level & 15)]
}

/// Whether light of `level` in the column `(z, x)` of the grid can arrive in the middle chunk.
pub fn reaches_middle(z: usize, x: usize, level: u8) -> bool {
    x < 64 && useful(level, z) >> x & 1 == 1
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_middle_chunk_matters_at_every_level_and_the_wall_at_none() {
        for level in 1..=15 {
            for z in 17..=32 {
                assert_eq!(useful(level, z) >> 17 & 0xFFFF, 0xFFFF);
            }
            assert_eq!(useful(level, 0), 0);
            assert_eq!(useful(level, 17) & 1, 0);
        }
        assert_eq!(useful(0, 20), 0);
    }

    #[test]
    fn a_level_reaches_one_step_less_than_its_value() {
        // Level 3 from two steps away arrives as 1; from three steps away nothing arrives.
        assert!(reaches_middle(17, 15, 3));
        assert!(!reaches_middle(17, 14, 3));
        assert!(reaches_middle(34, 33, 4));
        assert!(!reaches_middle(34, 34, 4));
        assert_eq!(useful_rows(1), 0xFFFF << 17);
    }
}
