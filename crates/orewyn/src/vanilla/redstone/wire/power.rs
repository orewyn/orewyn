//! The power of dust, and the order in which a change spreads (vanilla's
//! `DefaultRedstoneWireEvaluator`; the experimental evaluator is off).

use orewyn_shared::world::BlockPos;

use crate::vanilla::redstone::signal::Wires;
use crate::vanilla::redstone::state::Kind;
use crate::vanilla::redstone::{BlockId, Direction, Flags, Host, Redstone, offset};

impl Redstone {
    fn wire_power(&self, state: u32) -> u8 {
        let i = self.table.info(state);
        if i.kind == Kind::Wire { i.power } else { 0 }
    }

    /// The power from the dust around `pos`, one step down.
    fn incoming<H: Host>(&self, h: &H, pos: BlockPos) -> u8 {
        let above = offset(pos, Direction::Up);
        let mut best = 0;
        for dir in Direction::HORIZONTAL {
            let beside = offset(pos, dir);
            let state = h.state(beside);
            best = best.max(self.wire_power(state));
            let solid = h.is_conductor(beside, state);
            if solid && !h.is_conductor(above, h.state(above)) {
                best = best.max(self.wire_power(h.state(offset(beside, Direction::Up))));
            } else if !solid {
                best = best.max(self.wire_power(h.state(offset(beside, Direction::Down))));
            }
        }
        best.saturating_sub(1)
    }

    /// Sets the power of the dust and notifies the blocks within two steps.
    fn update_power<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let sources = self.best_neighbor_signal(h, pos, Wires::Silent);
        let target = if sources == 15 {
            15
        } else {
            sources.max(self.incoming(h, pos))
        };
        let i = self.table.info(state);
        if i.power == target {
            return;
        }
        if h.state(pos) == state {
            h.set_state(pos, self.table.with_power(state, target), Flags::SHAPES);
        }
        for near in java_set_order(pos) {
            h.update_neighbors(near, i.block);
        }
    }

    fn check_corner<H: Host>(&self, h: &mut H, pos: BlockPos, wire: BlockId) {
        if self.table.info(h.state(pos)).kind != Kind::Wire {
            return;
        }
        h.update_neighbors(pos, wire);
        for dir in Direction::ALL {
            h.update_neighbors(offset(pos, dir), wire);
        }
    }

    /// Notifies the dust that may now connect or stop connecting around corners.
    fn update_wire_corners<H: Host>(&self, h: &mut H, pos: BlockPos, wire: BlockId) {
        for dir in Direction::HORIZONTAL {
            self.check_corner(h, offset(pos, dir), wire);
        }
        for dir in Direction::HORIZONTAL {
            let beside = offset(pos, dir);
            let step = if h.is_conductor(beside, h.state(beside)) {
                Direction::Up
            } else {
                Direction::Down
            };
            self.check_corner(h, offset(beside, step), wire);
        }
    }

    pub(crate) fn wire_placed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        let block = self.table.info(state).block;
        self.update_power(h, pos, state);
        for dir in [Direction::Up, Direction::Down] {
            h.update_neighbors(offset(pos, dir), block);
        }
        self.update_wire_corners(h, pos, block);
    }

    pub(crate) fn wire_removed<H: Host>(&self, h: &mut H, pos: BlockPos, old: u32) {
        let block = self.table.info(old).block;
        Self::notify_all(h, pos, block);
        self.update_power(h, pos, old);
        self.update_wire_corners(h, pos, block);
    }

    pub(crate) fn wire_neighbor_changed<H: Host>(&self, h: &mut H, pos: BlockPos, state: u32) {
        if self.wire_survives(h, pos) {
            self.update_power(h, pos, state);
        } else {
            h.destroy(pos);
        }
    }
}

/// The seven positions that a power change notifies, in the order in which vanilla's
/// `HashSet` yields them: by hash bucket of 16, insertion order inside a bucket. The order
/// depends on the absolute position, and contraptions can observe it.
fn java_set_order(pos: BlockPos) -> [BlockPos; 7] {
    let mut set = [pos; 7];
    for (slot, dir) in set.iter_mut().skip(1).zip(Direction::ALL) {
        *slot = offset(pos, dir);
    }
    sort_like_java(&mut set);
    set
}

/// Sorts positions as a Java `HashSet` or `HashMap` of at most twelve `BlockPos` yields them,
/// which were added in the order given.
pub(crate) fn sort_like_java(positions: &mut [BlockPos]) {
    positions.sort_by_key(|p| {
        let hash = p.z.wrapping_mul(31).wrapping_add(p.y);
        let hash = hash.wrapping_mul(31).wrapping_add(p.x).cast_unsigned();
        (hash ^ (hash >> 16)) & 15
    });
}

#[cfg(test)]
mod tests {
    use orewyn_shared::world::BlockPos;

    use super::java_set_order;
    use crate::vanilla::redstone::{Direction, offset};

    /// The order that Java's `HashSet<BlockPos>` gave for these positions on JDK 25: 0 is the
    /// position, 1 to 6 are its neighbours in the order of [`Direction::ALL`].
    const JAVA: [((i32, i32, i32), [usize; 7]); 6] = [
        ((0, 0, 0), [0, 3, 5, 4, 6, 1, 2]),
        ((5, 101, 32), [0, 1, 4, 6, 2, 3, 5]),
        ((-3, 64, 17), [2, 3, 5, 0, 1, 4, 6]),
        ((1000, -60, -5000), [0, 1, 4, 6, 2, 3, 5]),
        ((15, 70, 15), [2, 3, 5, 0, 1, 4, 6]),
        ((-30_000_000, 319, 29_999_999), [2, 3, 5, 1, 4, 6, 0]),
    ];

    #[test]
    fn set_order_is_the_order_of_a_java_hash_set() {
        for ((x, y, z), want) in JAVA {
            let pos = BlockPos { x, y, z };
            let near: Vec<_> = std::iter::once(pos)
                .chain(Direction::ALL.iter().map(|&d| offset(pos, d)))
                .collect();
            let found: Vec<_> = java_set_order(pos)
                .iter()
                .map(|p| near.iter().position(|n| n == p).unwrap_or(9))
                .collect();
            assert_eq!(found, want, "{pos:?}");
        }
    }
}
