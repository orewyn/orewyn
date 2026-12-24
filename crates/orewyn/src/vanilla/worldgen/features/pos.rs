//! Block position arithmetic.

use crate::vanilla::worldgen::features::predicate::Dir;

/// A block position.
pub type Pos = [i32; 3];

/// `pos.offset(x, y, z)`.
#[must_use]
pub fn off(p: Pos, x: i32, y: i32, z: i32) -> Pos {
    [p[0] + x, p[1] + y, p[2] + z]
}

/// `pos.above(n)`.
#[must_use]
pub fn above(p: Pos, n: i32) -> Pos {
    [p[0], p[1] + n, p[2]]
}

/// `pos.below()`.
#[must_use]
pub fn below(p: Pos) -> Pos {
    [p[0], p[1] - 1, p[2]]
}

/// `pos.relative(dir, n)`.
#[must_use]
pub fn rel(p: Pos, dir: Dir, n: i32) -> Pos {
    let s = dir.step();
    [p[0] + s[0] * n, p[1] + s[1] * n, p[2] + s[2] * n]
}

/// `pos.distManhattan(other)`.
#[must_use]
pub fn dist_manhattan(a: Pos, b: Pos) -> i32 {
    (a[0] - b[0]).abs() + (a[1] - b[1]).abs() + (a[2] - b[2]).abs()
}
