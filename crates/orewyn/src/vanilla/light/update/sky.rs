//! The sky sources of the changed columns, moved as vanilla's `ChunkSkyLightSources` moves them.
//!
//! The lowest source of a column is not stored: it is the lowest cell from which the stored sky
//! light is 15 all the way up, because only a source has 15.

use std::collections::{BTreeMap, BTreeSet};

use orewyn_shared::world::behaviour::Pos;

use super::area::Area;
use super::flow::Flow;

/// The direction index of `down` in the light report.
const DOWN: usize = 0;

/// Moves the sources of every changed column, then takes away the light of every changed cell.
pub fn seed(area: &mut Area<'_>, flow: &mut Flow, changed: &[Pos]) {
    let mut columns: BTreeMap<[i32; 2], Vec<i32>> = BTreeMap::new();
    for &[x, y, z] in changed {
        columns.entry([x, z]).or_default().push(y);
    }
    let mut sources = BTreeSet::new();
    for ([x, z], heights) in columns {
        let old = lowest_source(area, x, z);
        let new = heights
            .iter()
            .fold(old, |low, &y| moved(area, [x, y, z], low));
        for y in new..old {
            flow.add_source(area, [x, y, z]);
        }
        for y in old..new {
            flow.take_away(area, [x, y, z]);
        }
        sources.extend(heights.iter().filter(|&&y| y >= new).map(|&y| [x, y, z]));
    }
    for &pos in changed {
        if sources.contains(&pos) {
            flow.renew_source(pos);
        } else {
            flow.take_away(area, pos);
        }
    }
}

/// The lowest source of a column: [`Area::floor`] where the column is open all the way.
fn lowest_source(area: &Area<'_>, x: i32, z: i32) -> i32 {
    let mut y = area.ceiling();
    while y > area.floor() && area.light(true, [x, y - 1, z]) == Some(15) {
        y -= 1;
    }
    y
}

/// Whether sky light cannot pass straight down from the block at `y` to the one below.
fn blocked(area: &Area<'_>, [x, y, z]: Pos) -> bool {
    let below = area.state([x, y - 1, z]);
    below.dampening != 0 || area.state([x, y, z]).occludes(below, DOWN)
}

/// Where the lowest source is after the block at `pos` changed.
fn moved(area: &Area<'_>, [x, y, z]: Pos, low: i32) -> i32 {
    if y + 1 < low {
        return low;
    }
    for top in [y + 1, y] {
        if blocked(area, [x, top, z]) {
            if top > low {
                return top;
            }
        } else if top == low {
            return source_below(area, [x, top - 1, z]);
        }
    }
    low
}

/// The lowest source at or below `top`.
fn source_below(area: &Area<'_>, [x, mut top, z]: Pos) -> i32 {
    while top > area.dimension.min_y {
        if blocked(area, [x, top, z]) {
            return top;
        }
        top -= 1;
    }
    area.floor()
}
