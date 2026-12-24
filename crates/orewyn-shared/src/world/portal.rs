//! The Nether portal frame rule (vanilla's `PortalShape`), shared by the blocks that keep a
//! portal standing and by the kernel that lights one and travels through it.

use crate::world::behaviour::Pos;

/// The narrowest and widest inside of a frame.
const WIDTH: core::ops::RangeInclusive<i32> = 2..=21;
/// The lowest and highest inside of a frame.
const HEIGHT: core::ops::RangeInclusive<i32> = 3..=21;

/// What the frame rule sees of one block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cell {
    /// Air or fire.
    Open,
    /// A Nether portal block.
    Portal,
    /// Obsidian, the frame.
    Frame,
    /// Anything else, and unloaded blocks.
    Other,
}

impl Cell {
    const fn empty(self) -> bool {
        matches!(self, Self::Open | Self::Portal)
    }
}

/// The inside of a frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Shape {
    /// Whether the portal spans the x axis, else the z axis.
    pub axis_x: bool,
    /// The lowest block on the side that vanilla counts from: east for x, north for z.
    pub bottom_left: Pos,
    /// Blocks across.
    pub width: i32,
    /// Blocks up.
    pub height: i32,
    /// How many of the blocks are already portal.
    pub portals: i32,
}

impl Shape {
    /// Whether it is a frame of an allowed size.
    #[must_use]
    pub fn is_valid(&self) -> bool {
        WIDTH.contains(&self.width) && HEIGHT.contains(&self.height)
    }

    /// Whether every block inside is portal.
    #[must_use]
    pub fn is_complete(&self) -> bool {
        self.is_valid() && self.portals == self.width.saturating_mul(self.height)
    }

    /// The blocks inside.
    pub fn blocks(&self) -> impl Iterator<Item = Pos> + '_ {
        let step = right(self.axis_x);
        (0..self.height).flat_map(move |up| {
            (0..self.width).map(move |across| offset(self.bottom_left, step, across, up))
        })
    }
}

/// The direction from `bottom_left` across the portal.
const fn right(axis_x: bool) -> [i32; 2] {
    if axis_x { [-1, 0] } else { [0, 1] }
}

const fn offset([x, y, z]: Pos, [dx, dz]: [i32; 2], across: i32, up: i32) -> Pos {
    [
        x.saturating_add(dx.saturating_mul(across)),
        y.saturating_add(up),
        z.saturating_add(dz.saturating_mul(across)),
    ]
}

/// The shape around `pos` on one axis (`findAnyShape`). A broken frame has no width or height.
pub fn find(cell: impl Fn(Pos) -> Cell, pos: Pos, axis_x: bool, min_y: i32) -> Shape {
    let mut shape = Shape {
        axis_x,
        bottom_left: pos,
        width: 0,
        height: 0,
        portals: 0,
    };
    let step = right(axis_x);
    let mut low = pos;
    let floor = min_y.max(pos[1].saturating_sub(*HEIGHT.end()));
    while low[1] > floor && cell(offset(low, [0, 0], 0, -1)).empty() {
        low = offset(low, [0, 0], 0, -1);
    }
    let left = [-step[0], -step[1]];
    let Some(edge) = to_edge(&cell, low, left).checked_sub(1).filter(|e| *e >= 0) else {
        return shape;
    };
    shape.bottom_left = offset(low, left, edge, 0);
    let width = to_edge(&cell, shape.bottom_left, step);
    if !WIDTH.contains(&width) {
        return shape;
    }
    shape.width = width;
    let (height, portals) = rise(&cell, shape.bottom_left, step, width);
    let lid = (0..width).all(|i| cell(offset(shape.bottom_left, step, i, height)) == Cell::Frame);
    if HEIGHT.contains(&height) && lid {
        shape.height = height;
        shape.portals = portals;
    }
    shape
}

/// The blocks from `from` to the frame in one direction, over a floor of frame; 0 without one.
fn to_edge(cell: &impl Fn(Pos) -> Cell, from: Pos, step: [i32; 2]) -> i32 {
    for across in 0..=*WIDTH.end() {
        let at = offset(from, step, across, 0);
        let here = cell(at);
        if !here.empty() {
            return if here == Cell::Frame { across } else { 0 };
        }
        if cell(offset(at, step, 0, -1)) != Cell::Frame {
            break;
        }
    }
    0
}

/// The rows above `bottom_left` that are empty between two frame blocks, and the portal blocks
/// in them.
fn rise(cell: &impl Fn(Pos) -> Cell, from: Pos, step: [i32; 2], width: i32) -> (i32, i32) {
    let mut portals = 0;
    for up in 0..*HEIGHT.end() {
        let sides = [-1, width].map(|i| cell(offset(from, step, i, up)));
        if sides != [Cell::Frame; 2] {
            return (up, portals);
        }
        let mut row = 0;
        for i in 0..width {
            match cell(offset(from, step, i, up)) {
                Cell::Portal => row += 1,
                Cell::Open => {}
                Cell::Frame | Cell::Other => return (up, portals),
            }
        }
        portals += row;
    }
    (*HEIGHT.end(), portals)
}

/// The empty frame that fire at `pos` lights (`findEmptyPortalShape`): the x axis first.
pub fn find_empty(cell: impl Fn(Pos) -> Cell, pos: Pos, min_y: i32) -> Option<Shape> {
    [true, false]
        .into_iter()
        .map(|axis_x| find(&cell, pos, axis_x, min_y))
        .find(|s| s.is_valid() && s.portals == 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A frame in the x-y plane around `width` by `height` blocks from (0, 1, 0).
    fn framed(width: i32, height: i32) -> impl Fn(Pos) -> Cell {
        move |[x, y, z]| {
            let inside = z == 0 && (0..width).contains(&x) && (1..=height).contains(&y);
            let ring = z == 0 && (-1..=width).contains(&x) && (0..=height + 1).contains(&y);
            match (inside, ring) {
                (true, _) => Cell::Open,
                (false, true) => Cell::Frame,
                _ => Cell::Other,
            }
        }
    }

    #[test]
    fn a_frame_of_an_allowed_size_is_found_from_any_block_inside() {
        let shape = find_empty(framed(2, 3), [1, 3, 0], -64).expect("a frame");
        assert_eq!((shape.width, shape.height, shape.axis_x), (2, 3, true));
        assert_eq!(shape.blocks().count(), 6);
        assert!(shape.blocks().all(|p| framed(2, 3)(p) == Cell::Open));
        assert!(find_empty(framed(21, 21), [0, 1, 0], -64).is_some());
    }

    #[test]
    fn a_frame_that_is_too_small_or_too_large_is_none() {
        for (width, height) in [(1, 3), (2, 2), (22, 3), (2, 22)] {
            assert_eq!(find_empty(framed(width, height), [0, 1, 0], -64), None);
        }
    }
}
