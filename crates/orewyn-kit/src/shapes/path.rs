//! Straight lines of blocks.

use alloc::vec::Vec;

use super::{MAX_BLOCKS, TooLarge};
use crate::geom::BlockPos;

/// The blocks on the straight line from `from` to `to`, both included, in
/// order from `from`. Each step moves to a block that shares a face, edge or corner.
///
/// # Errors
/// [`TooLarge`] when the line is longer than [`MAX_BLOCKS`].
pub fn line(from: BlockPos, to: BlockPos) -> Result<Vec<BlockPos>, TooLarge> {
    let start = [i64::from(from.x), i64::from(from.y), i64::from(from.z)];
    let delta = [
        i64::from(to.x) - start[0],
        i64::from(to.y) - start[1],
        i64::from(to.z) - start[2],
    ];
    let steps = delta.iter().map(|v| v.unsigned_abs()).max().unwrap_or(0);
    if steps >= MAX_BLOCKS as u64 {
        return Err(TooLarge { volume: steps + 1 });
    }
    // Both fit in i64: steps is below MAX_BLOCKS.
    let total = i64::try_from(steps.max(1)).unwrap_or(1);
    let mut out = Vec::with_capacity(usize::try_from(steps + 1).unwrap_or(0));
    for step in 0..=i64::try_from(steps).unwrap_or(0) {
        // The nearest block to start + delta * step / total, exact in integers.
        let axis = |k: usize| -> i32 {
            let num = delta[k] * step;
            let rounded = (2 * num + total * num.signum()) / (2 * total);
            i32::try_from(start[k] + rounded).unwrap_or(0)
        };
        out.push(BlockPos::new(axis(0), axis(1), axis(2)));
    }
    Ok(out)
}
