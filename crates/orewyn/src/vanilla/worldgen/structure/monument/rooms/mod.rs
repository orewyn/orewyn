//! The `postProcess` of each room, as tables of boxes and the doors that the grid opens.

mod cell;
mod double;
mod simple;
mod stacked;
mod tall;
mod wing;

use super::fit::{Kind, Room};
use super::grid::{Grid, Node};
use super::painter::Painter;

/// Places the part of `room` that lies in the chunk.
pub(super) fn place(p: &mut Painter<'_, '_>, grid: &Grid, room: &Room) {
    let cell = grid.node(room.cell);
    match room.kind {
        Kind::Entry => cell::entry(p, cell),
        Kind::Core => cell::core(p),
        Kind::Penthouse => cell::penthouse(p),
        Kind::Simple(design) => simple::room(p, cell, design),
        Kind::SimpleTop => simple::top(p, cell),
        Kind::DoubleX => double::x(p, cell),
        Kind::DoubleZ => double::z(p, cell),
        Kind::DoubleY => tall::y(p, cell),
        Kind::DoubleXy => tall::xy(p, cell),
        Kind::DoubleYz => stacked::yz(p, cell),
        Kind::Wing(design) => wing::wing(p, design),
    }
}

/// The floor of a room above the ground floor.
fn upper_floor(p: &mut Painter<'_, '_>, cell: Node<'_>, offset: (i32, i32)) {
    if cell.id >= 25 {
        p.floor(offset, cell);
    }
}
