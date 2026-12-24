//! `generateRoomGraph`: a 5 by 3 by 5 grid of possible rooms, with openings that are closed
//! at random while every room keeps a way to the entry.

use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};

/// `Direction.get3DDataValue`; the opposite of a direction is `d ^ 1`.
pub(super) const DOWN: usize = 0;
pub(super) const UP: usize = 1;
pub(super) const NORTH: usize = 2;
pub(super) const SOUTH: usize = 3;
pub(super) const WEST: usize = 4;
pub(super) const EAST: usize = 5;

/// The steps of the six directions.
const STEPS: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [0, 0, -1],
    [0, 0, 1],
    [-1, 0, 0],
    [1, 0, 0],
];

/// The cells of the grid. The rooms above the roof and in the wings come after them.
pub(super) const CELLS: usize = 75;
const ROOF: usize = CELLS;
const LEFT_WING: usize = CELLS + 1;
const RIGHT_WING: usize = CELLS + 2;

/// `RoomDefinition`.
#[derive(Clone, Debug, Default)]
struct Cell {
    present: bool,
    next: [Option<usize>; 6],
    open: [bool; 6],
    source: bool,
    scanned: u32,
}

/// The rooms and how they connect.
#[derive(Clone, Debug)]
pub(super) struct Grid {
    cells: Vec<Cell>,
    /// The cell of the core room, the lowest of its eight.
    pub(super) core: usize,
}

/// The index of the cell at room coordinates.
const fn index(x: i32, y: i32, z: i32) -> usize {
    java::index(y * 25 + z * 5 + x)
}

/// The entry room.
pub(super) const SOURCE: usize = index(2, 0, 0);

/// One cell of a grid.
#[derive(Clone, Copy)]
pub(super) struct Node<'a> {
    grid: &'a Grid,
    /// The position in the grid.
    pub(super) id: usize,
}

impl<'a> Node<'a> {
    /// Whether there is an opening in direction `d`.
    pub(super) fn open(self, d: usize) -> bool {
        self.grid.cells[self.id].open[d]
    }

    /// Whether there is a room in direction `d`.
    pub(super) fn has(self, d: usize) -> bool {
        self.grid.cells[self.id].next[d].is_some()
    }

    /// The room in direction `d`, or this one where there is none. Callers ask only for
    /// directions that the room's shape guarantees.
    pub(super) fn to(self, d: usize) -> Node<'a> {
        let id = self.grid.cells[self.id].next[d].unwrap_or(self.id);
        Node { id, ..self }
    }

    /// `countOpenings`.
    pub(super) fn openings(self) -> usize {
        self.grid.cells[self.id].open.iter().filter(|&&o| o).count()
    }
}

impl Grid {
    /// The cell `id`.
    pub(super) fn node(&self, id: usize) -> Node<'_> {
        Node { grid: self, id }
    }

    fn connect(&mut self, from: usize, d: usize, to: usize) {
        self.cells[from].next[d] = Some(to);
        self.cells[to].next[d ^ 1] = Some(from);
    }

    /// The grid, and its rooms in the order in which they are furnished.
    pub(super) fn new(random: &mut LegacyRandom) -> (Self, Vec<usize>) {
        let mut grid = Self {
            cells: vec![Cell::default(); CELLS + 3],
            core: 0,
        };
        grid.lay_out();
        grid.connect(index(2, 2, 0), UP, ROOF);
        grid.connect(index(0, 1, 0), SOUTH, LEFT_WING);
        grid.connect(index(4, 1, 0), SOUTH, RIGHT_WING);
        grid.cells[SOURCE].source = true;
        grid.core = index(random.next_int_bounded(4), 0, 2);
        let mut order: Vec<usize> = (0..CELLS).filter(|&i| grid.cells[i].present).collect();
        for &id in order.iter().chain([&ROOF]) {
            let cell = &mut grid.cells[id];
            cell.open = cell.next.map(|n| n.is_some());
        }
        random.shuffle(&mut order);
        grid.close_openings(random, &order);
        order.extend([ROOF, LEFT_WING, RIGHT_WING]);
        (grid, order)
    }

    /// The cells of the two full floors and of the small top floor, and their neighbours.
    fn lay_out(&mut self) {
        for (y, xs, zs) in [(0, 0..5, 0..4), (1, 0..5, 0..4), (2, 1..4, 0..2)] {
            for x in xs {
                for z in zs.clone() {
                    self.cells[index(x, y, z)].present = true;
                }
            }
        }
        for x in 0..5 {
            for z in 0..5 {
                for y in 0..3 {
                    self.neighbours([x, y, z]);
                }
            }
        }
    }

    fn neighbours(&mut self, [x, y, z]: [i32; 3]) {
        let from = index(x, y, z);
        if !self.cells[from].present {
            return;
        }
        for (d, [dx, dy, dz]) in STEPS.into_iter().enumerate() {
            let (nx, ny, nz) = (x + dx, y + dy, z + dz);
            let inside = (0..5).contains(&nx) && (0..3).contains(&ny) && (0..5).contains(&nz);
            if inside && self.cells[index(nx, ny, nz)].present {
                // The grid counts z towards north.
                let d = if nz == z { d } else { d ^ 1 };
                self.connect(from, d, index(nx, ny, nz));
            }
        }
    }

    fn close_openings(&mut self, random: &mut LegacyRandom, order: &[usize]) {
        let mut scan = 1;
        for &id in order {
            let (mut closed, mut tries) = (0, 0);
            while closed < 2 && tries < 5 {
                tries += 1;
                let d = java::index(random.next_int_bounded(6));
                let (true, Some(other)) = (self.cells[id].open[d], self.cells[id].next[d]) else {
                    continue;
                };
                self.cells[id].open[d] = false;
                self.cells[other].open[d ^ 1] = false;
                let near = self.reaches_source(id, scan);
                scan += 1;
                let both = near && {
                    let far = self.reaches_source(other, scan);
                    scan += 1;
                    far
                };
                if both {
                    closed += 1;
                } else {
                    self.cells[id].open[d] = true;
                    self.cells[other].open[d ^ 1] = true;
                }
            }
        }
    }

    /// `findSource`.
    fn reaches_source(&mut self, id: usize, scan: u32) -> bool {
        if self.cells[id].source {
            return true;
        }
        self.cells[id].scanned = scan;
        for d in 0..6 {
            if let Some(n) = self.cells[id].next[d]
                && self.cells[id].open[d]
                && self.cells[n].scanned != scan
                && self.reaches_source(n, scan)
            {
                return true;
            }
        }
        false
    }
}
