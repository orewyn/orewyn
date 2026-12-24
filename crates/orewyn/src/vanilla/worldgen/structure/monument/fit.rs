//! Which kind of room each cell of the grid becomes (the `MonumentRoomFitter`s).

use super::grid::{CELLS, EAST, Grid, NORTH, Node, SOURCE, SOUTH, UP, WEST};
use crate::vanilla::worldgen::math::java;
use crate::vanilla::worldgen::random::{LegacyRandom, RandomSource};
use crate::vanilla::worldgen::structure::coded::Frame;
use crate::vanilla::worldgen::structure::geom::{BBox, Direction};

/// The shape of a room, with what was drawn for it.
#[derive(Clone, Copy, Debug)]
pub(super) enum Kind {
    Entry,
    Core,
    DoubleX,
    DoubleXy,
    DoubleY,
    DoubleYz,
    DoubleZ,
    /// The design, of three.
    Simple(i32),
    SimpleTop,
    /// The design, of two.
    Wing(i32),
    Penthouse,
}

/// One room piece inside the building.
#[derive(Debug)]
pub(super) struct Room {
    pub(super) frame: Frame,
    pub(super) kind: Kind,
    /// The cell it starts at; the wings and the penthouse have none.
    pub(super) cell: usize,
}

impl Room {
    pub(super) fn wing(bbox: BBox, facing: Direction, drawn: i32) -> Self {
        Self::boxed(bbox, facing, Kind::Wing(drawn & 1))
    }

    pub(super) fn penthouse(bbox: BBox, facing: Direction) -> Self {
        Self::boxed(bbox, facing, Kind::Penthouse)
    }

    fn boxed(bbox: BBox, facing: Direction, kind: Kind) -> Self {
        Self {
            frame: Frame::new(bbox, Some(facing), 1),
            kind,
            cell: 0,
        }
    }

    /// A room of `size` in cells, placed at its cell relative to the building's grid.
    fn at(cell: usize, facing: Direction, kind: Kind) -> Self {
        let [w, h, d] = size(kind);
        let i = java::count(cell);
        let (x, y, z) = (i % 5, i / 25, i / 5 % 5);
        let bbox = Frame::oriented_box([0, 0, 0], facing, [w * 8, h * 4, d * 8]);
        let by = match facing {
            Direction::North => [x * 8, y * 4, -(z + d) * 8 + 1],
            Direction::South => [x * 8, y * 4, z * 8],
            Direction::West => [-(z + d) * 8 + 1, y * 4, x * 8],
            _ => [z * 8, y * 4, x * 8],
        };
        Self {
            frame: Frame::new(bbox.moved(by), Some(facing), 1),
            kind,
            cell,
        }
    }
}

/// The cells that a room covers in x, y and z.
fn size(kind: Kind) -> [i32; 3] {
    match kind {
        Kind::Core => [2, 2, 2],
        Kind::DoubleX => [2, 1, 1],
        Kind::DoubleXy => [2, 2, 1],
        Kind::DoubleY => [1, 2, 1],
        Kind::DoubleYz => [1, 2, 2],
        Kind::DoubleZ => [1, 1, 2],
        _ => [1, 1, 1],
    }
}

/// The directions from a room's cell to the other cells that it takes.
fn covers(kind: Kind) -> &'static [&'static [usize]] {
    match kind {
        Kind::Core => &[
            &[EAST],
            &[NORTH],
            &[EAST, NORTH],
            &[UP],
            &[EAST, UP],
            &[NORTH, UP],
            &[EAST, NORTH, UP],
        ],
        Kind::DoubleX => &[&[EAST]],
        Kind::DoubleXy => &[&[EAST], &[UP], &[EAST, UP]],
        Kind::DoubleY => &[&[UP]],
        Kind::DoubleYz => &[&[NORTH], &[UP], &[NORTH, UP]],
        Kind::DoubleZ => &[&[NORTH]],
        _ => &[],
    }
}

fn claim(claimed: &mut [bool], node: Node<'_>, kind: Kind) {
    claimed[node.id] = true;
    for path in covers(kind) {
        let end = path.iter().fold(node, |n, &d| n.to(d));
        claimed[end.id] = true;
    }
}

/// The first shape that fits at `node`, in the order of the fitters.
fn fit(random: &mut LegacyRandom, claimed: &[bool], node: Node<'_>) -> Kind {
    let free = |n: Node<'_>, d: usize| n.open(d) && !claimed[n.to(d).id];
    let both = |d: usize| free(node, d) && free(node, UP) && free(node.to(d), UP);
    if both(EAST) {
        Kind::DoubleXy
    } else if both(NORTH) {
        Kind::DoubleYz
    } else if free(node, NORTH) {
        Kind::DoubleZ
    } else if free(node, EAST) {
        Kind::DoubleX
    } else if free(node, UP) {
        Kind::DoubleY
    } else if ![WEST, EAST, NORTH, SOUTH, UP]
        .into_iter()
        .any(|d| node.open(d))
    {
        Kind::SimpleTop
    } else {
        Kind::Simple(random.next_int_bounded(3))
    }
}

/// The entry, the core and then a room for every cell still free.
pub(super) fn furnish(
    random: &mut LegacyRandom,
    grid: &Grid,
    order: &[usize],
    facing: Direction,
) -> Vec<Room> {
    let mut claimed = vec![false; CELLS + 3];
    claimed[CELLS..].fill(true);
    claimed[SOURCE] = true;
    claim(&mut claimed, grid.node(grid.core), Kind::Core);
    let mut rooms = vec![
        Room::at(SOURCE, facing, Kind::Entry),
        Room::at(grid.core, facing, Kind::Core),
    ];
    for &cell in order {
        if claimed[cell] {
            continue;
        }
        let kind = fit(random, &claimed, grid.node(cell));
        claim(&mut claimed, grid.node(cell), kind);
        rooms.push(Room::at(cell, facing, kind));
    }
    rooms
}
