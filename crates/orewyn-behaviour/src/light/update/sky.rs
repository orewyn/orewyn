//! The sky sources of the changed columns, moved as vanilla's `ChunkSkyLightSources` moves them.
//!
//! The lowest source of a column is not stored: it is the lowest cell from which the stored sky
//! light is 15 all the way up, because only a source has 15.

use orewyn_shared::world::behaviour::Pos;

use super::area::{Area, Cell};
use super::flow::Flow;

/// The direction index of `down` in the light report.
const DOWN: usize = 0;

/// Moves the sources of every changed column, then takes away the light of every changed cell.
pub fn seed(area: &mut Area<'_>, flow: &mut Flow, changed: &[Pos]) {
    // Column by column, and in a column in the order of the changes.
    let mut columns = changed.to_vec();
    columns.sort_by_key(|&[x, _, z]| (x, z));
    let mut sources = Vec::new();
    for heights in columns.chunk_by(|a, b| (a[0], a[2]) == (b[0], b[2])) {
        move_sources(area, flow, heights, &mut sources);
    }
    sources.sort_unstable();
    for &pos in changed {
        let Some(cell) = area.cell(pos) else {
            continue;
        };
        if sources.binary_search(&pos).is_ok() {
            flow.renew_source(cell);
        } else {
            flow.take_away(area, cell);
        }
    }
}

/// Moves the source of one column to where the changed blocks put it, and notes the changes
/// that are sources.
fn move_sources(area: &mut Area<'_>, flow: &mut Flow, changed: &[Pos], sources: &mut Vec<Pos>) {
    let Some(&[x, _, z]) = changed.first() else {
        return;
    };
    let Some(column) = area.column(x, z) else {
        return;
    };
    let old = lowest_source(area, column);
    let new = changed
        .iter()
        .fold(old, |low, &[_, y, _]| moved(area, column, y, low));
    for y in new..old {
        if let Some(cell) = area.up(column, y) {
            flow.add_source(area, cell);
        }
    }
    for y in old..new {
        if let Some(cell) = area.up(column, y) {
            flow.take_away(area, cell);
        }
    }
    sources.extend(changed.iter().filter(|p| p[1] >= new));
}

/// The lowest source of a column: [`Area::floor`] where the column is open all the way. A
/// chunk section that is lit in full is passed in one step.
fn lowest_source(area: &Area<'_>, column: Cell) -> i32 {
    let mut y = area.ceiling();
    while let Some(cell) = area.up(column, y - 1) {
        if area.is_all(true, cell, 15) {
            // The bottom of the section of `y - 1`: the floor is the bottom of one too.
            y -= (y - 1 - area.floor()) % 16 + 1;
        } else if area.light(true, cell) == Some(15) {
            y -= 1;
        } else {
            break;
        }
    }
    y
}

/// Whether sky light cannot pass straight down from the block at `y` to the one below.
fn blocked(area: &Area<'_>, column: Cell, y: i32) -> bool {
    let below = area.state_at(column, y - 1);
    below.dampening != 0 || area.state_at(column, y).occludes(below, DOWN)
}

/// Where the lowest source is after the block at `y` changed.
fn moved(area: &Area<'_>, column: Cell, y: i32, low: i32) -> i32 {
    if y + 1 < low {
        return low;
    }
    for top in [y + 1, y] {
        if blocked(area, column, top) {
            if top > low {
                return top;
            }
        } else if top == low {
            return source_below(area, column, top - 1);
        }
    }
    low
}

/// The lowest source at or below `top`.
fn source_below(area: &Area<'_>, column: Cell, mut top: i32) -> i32 {
    while top > area.dimension.min_y {
        if blocked(area, column, top) {
            return top;
        }
        top -= 1;
    }
    area.floor()
}
