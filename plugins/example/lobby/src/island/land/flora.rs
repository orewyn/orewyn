//! Woods on the ledges: one tree at most in each cell of a grid, so that any chunk can tell
//! which trees reach into it.

use super::super::brush::{hash, leaves, log};
use super::super::canvas::Canvas;
use super::{path, rock, shape, water};
use crate::layout::RADIUS;

const CELL: i32 = 6;

/// The tree of a cell: its foot, or `None` where none grows.
fn tree_in(cx: i32, cz: i32) -> Option<(i32, i32, i32)> {
    let roll = hash(cx, 13, cz);
    if roll % 5 == 0 {
        return None;
    }
    let jitter = |shift: u32| i32::try_from((roll >> shift) % 4).unwrap_or(0);
    let (x, z) = (cx * CELL + jitter(3), cz * CELL + jitter(9));
    let clear = x * x + z * z > (RADIUS + 3) * (RADIUS + 3) && shape::inland(x, z) > 2;
    let near_path = (-2..=2).any(|d| path::level(x + d, z).or(path::level(x, z + d)).is_some());
    if !clear || near_path || water::wet(x, z) || water::wet(x + 1, z) || water::wet(x - 1, z) {
        return None;
    }
    let y = shape::top(x, z);
    let flat = [(1, 0), (-1, 0), (0, 1), (0, -1)]
        .iter()
        .all(|(dx, dz)| (shape::top(x + dx, z + dz) - y).abs() < 3);
    (flat && rock::cover(x, y, z, 0).1).then_some((x, y + 1, z))
}

/// A spruce on high ground, an oak or a birch lower down.
fn tree(canvas: &mut Canvas<'_>, (x, y, z): (i32, i32, i32)) {
    let roll = hash(x, 17, z);
    let height = 4 + i32::try_from(roll % 4).unwrap_or(0);
    let spruce = y > 100 || roll % 3 == 0;
    let kind = match (spruce, roll % 4) {
        (true, _) => "spruce",
        (false, 0) => "birch",
        _ => "oak",
    };
    // The radius of each layer of leaves, from the top down.
    let crown: &[i32] = if spruce {
        &[0, 1, 1, 2, 1, 3, 2]
    } else {
        &[1, 2, 3, 3, 2]
    };
    let top = y + height + 1;
    for (down, r) in (0..).zip(crown) {
        for dx in -r..=*r {
            for dz in -r..=*r {
                if dx * dx + dz * dz <= r * r + i32::from(*r > 1) {
                    canvas.set(x + dx, top - down, z + dz, &leaves(kind));
                }
            }
        }
    }
    for dy in 0..height {
        canvas.set(x, y + dy, z, &log(kind, "y"));
    }
}

/// Draws every tree that reaches into the chunk.
pub fn paint(canvas: &mut Canvas<'_>) {
    let (x0, z0) = canvas.origin();
    let cells = |from: i32| (from - 6).div_euclid(CELL)..=(from + 18).div_euclid(CELL);
    for cx in cells(x0) {
        for cz in cells(z0) {
            if let Some(foot) = tree_in(cx, cz) {
                tree(canvas, foot);
            }
        }
    }
}
