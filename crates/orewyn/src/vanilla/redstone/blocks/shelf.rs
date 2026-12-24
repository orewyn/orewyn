//! Wooden shelves: powered ones that face the same way join into chains of up to three
//! (`ShelfBlock` and `SideChainPartBlock`).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::state::{CHAIN, Info, Kind, Prop};
use crate::vanilla::redstone::{Direction, Flags, Host, Noise, Redstone, offset};

/// The longest chain.
const LONGEST: usize = 3;
const UNCONNECTED: u8 = 0;
const RIGHT: u8 = 1;
const CENTER: u8 = 2;
const LEFT: u8 = 3;
const _: () = assert!(CHAIN.len() == 4);

/// The two ways along a chain, as seen by one who looks at the shelf.
fn left_of(facing: Direction) -> Direction {
    facing.clockwise()
}

fn right_of(facing: Direction) -> Direction {
    facing.clockwise().opposite()
}

/// The part of a shelf that gains a neighbour to the left or to the right.
const fn joined(part: u8, to_left: bool) -> u8 {
    match (part, to_left) {
        (UNCONNECTED | RIGHT, true) => RIGHT,
        (UNCONNECTED | LEFT, false) => LEFT,
        _ => CENTER,
    }
}

/// The part of a shelf that loses its neighbour to the left or to the right.
const fn parted(part: u8, from_left: bool) -> u8 {
    match (part, from_left) {
        (RIGHT, true) | (LEFT, false) => UNCONNECTED,
        (CENTER, true) => LEFT,
        (CENTER, false) => RIGHT,
        _ => part,
    }
}

impl Redstone {
    pub(crate) fn shelf_check<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let powered = self.has_neighbor_signal(h, pos);
        if powered == self.table.info(state).powered {
            return;
        }
        let mut next = self.table.with_bool(state, Prop::Powered, powered);
        if !powered {
            next = self.table.with_chain(next, UNCONNECTED);
        }
        h.set_state(pos, next, Flags::ALL);
        h.noise(pos, Noise::Shelf { powered });
    }

    /// The powered shelf at `pos` that faces `facing`.
    fn link<H: Host>(&self, h: &H, pos: BlockPos, facing: Direction) -> Option<Info> {
        let i = self.table.info(h.state(pos));
        (i.kind == Kind::Shelf && i.powered && i.facing == facing).then_some(i)
    }

    /// How many shelves are in the chain that the one at `pos` belongs to.
    fn chain_length<H: Host>(&self, h: &H, pos: BlockPos, facing: Direction) -> usize {
        let mut length = 1;
        for (way, part) in [(left_of(facing), LEFT), (right_of(facing), RIGHT)] {
            let mut at = pos;
            for _ in 1..LONGEST {
                at = offset(at, way);
                let Some(next) = self.link(h, at, facing) else {
                    break;
                };
                if next.chain != CENTER && next.chain != part {
                    break;
                }
                length += 1;
                if next.chain != CENTER {
                    break;
                }
            }
        }
        length
    }

    fn set_part<H: Host>(&self, h: &mut H, pos: BlockPos, part: u8) {
        let state = h.state(pos);
        if self.table.info(state).chain != part {
            h.set_state(pos, self.table.with_chain(state, part), Flags::ALL);
        }
    }

    /// `onPlace`: a powered shelf joins its neighbours, another one leaves them.
    pub(crate) fn shelf_placed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32, old: u32) {
        let i = self.table.info(state);
        if !i.powered {
            self.shelf_unchain(h, pos, &i);
            return;
        }
        let before = self.table.info(old);
        let was_joined =
            before.kind == Kind::Shelf && before.powered && before.chain != UNCONNECTED;
        // A change that a neighbour made while it joined.
        if i.chain != UNCONNECTED || was_joined {
            return;
        }
        let (mut part, mut length) = (UNCONNECTED, 1);
        for (way, to_left) in [(left_of(i.facing), true), (right_of(i.facing), false)] {
            let next = offset(pos, way);
            let Some(other) = self.link(h, next, i.facing) else {
                continue;
            };
            let more = self.chain_length(h, next, i.facing);
            if length + more <= LONGEST {
                part = joined(part, to_left);
                length += more;
                self.set_part(h, next, joined(other.chain, !to_left));
            }
        }
        self.set_part(h, pos, part);
    }

    /// The neighbours of a shelf that lost its signal or is gone let go of it.
    pub(crate) fn shelf_unchain<H: Host>(&self, h: &mut H, pos: BlockPos, i: &Info) {
        for (way, from_left) in [(left_of(i.facing), false), (right_of(i.facing), true)] {
            let next = offset(pos, way);
            if let Some(other) = self.link(h, next, i.facing) {
                self.set_part(h, next, parted(other.chain, from_left));
            }
        }
    }
}
