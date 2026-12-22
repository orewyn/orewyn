//! `Column.scan`: the ends of the run of blocks that holds a position.

use super::region::Region;
use super::registry::State;

/// The Y of the first block past the run in one direction (`step` is 1 or -1), when it is within
/// reach and is an edge.
pub fn scan_end(
    region: &Region,
    [x, mut y, z]: [i32; 3],
    step: i32,
    range: i32,
    inside: &dyn Fn(&Region, State) -> bool,
    edge: &dyn Fn(&Region, State) -> bool,
) -> Option<i32> {
    for _ in 1..range {
        if !inside(region, region.get(x, y, z)) {
            break;
        }
        y += step;
    }
    edge(region, region.get(x, y, z)).then_some(y)
}
