//! A bit set of the voxels in the box of a tree, with a walk over its faces.

use crate::vanilla::worldgen::features::pos::Pos;
use crate::vanilla::worldgen::features::predicate::Dir;
use crate::vanilla::worldgen::math::java;

/// The filled cells of a box.
pub(super) struct Shape {
    lo: Pos,
    span: [i32; 3],
    cells: Vec<bool>,
}

impl Shape {
    /// An empty shape of the box from `lo` to `hi`, both inside.
    pub(super) fn new(lo: Pos, hi: Pos) -> Self {
        let span = [0, 1, 2].map(|i| hi[i] - lo[i] + 1);
        let cells = vec![false; java::index(span[0] * span[1] * span[2])];
        Self { lo, span, cells }
    }

    fn index(&self, q: Pos) -> Option<usize> {
        let at = [0, 1, 2].map(|i| q[i] - self.lo[i]);
        let inside = (0..3).all(|i| (0..self.span[i]).contains(&at[i]));
        inside.then(|| java::index((at[0] * self.span[1] + at[1]) * self.span[2] + at[2]))
    }

    /// Whether the cell at `q` is filled; `None` outside the box.
    pub(super) fn holds(&self, q: Pos) -> Option<bool> {
        self.index(q).map(|i| self.cells[i])
    }

    /// Fills the cell at `q`, if it is in the box.
    pub(super) fn fill(&mut self, q: Pos) {
        if let Some(i) = self.index(q) {
            self.cells[i] = true;
        }
    }

    /// Calls `face` with each filled cell that has an empty side, and that side: first the sides
    /// along Z, then along Y, then along X, each line from its low end.
    pub(super) fn for_all_faces(&self, mut face: impl FnMut(Pos, Dir)) {
        // The axes of each pass, as `AxisCycle` turns them: outer, inner, along.
        for [a, b, c] in [[0, 1, 2], [2, 0, 1], [1, 2, 0]] {
            for i in 0..self.span[a] {
                for j in 0..self.span[b] {
                    let mut start = self.lo;
                    start[a] += i;
                    start[b] += j;
                    self.line_faces(start, c, &mut face);
                }
            }
        }
    }

    /// The faces of the line of cells from `start` along `axis`, from its low end.
    fn line_faces(&self, start: Pos, axis: usize, face: &mut impl FnMut(Pos, Dir)) {
        let ends = [
            [Dir::West, Dir::East],
            [Dir::Down, Dir::Up],
            [Dir::North, Dir::South],
        ];
        let [negative, positive] = ends[axis];
        let cell = |k: i32| {
            let mut q = start;
            q[axis] += k;
            q
        };
        let mut before = false;
        for k in 0..=self.span[axis] {
            let full = self.holds(cell(k)) == Some(true);
            if full && !before {
                face(cell(k), negative);
            }
            if before && !full {
                face(cell(k - 1), positive);
            }
            before = full;
        }
    }
}
