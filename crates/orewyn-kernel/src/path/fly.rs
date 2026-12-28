//! Flying.

use orewyn_random::{LegacyRandom, RandomSource as _};
use orewyn_shared::world::BlockPos;

use super::ctx::{Ctx, containing, floor, offset};
use super::nodes::NONE;
use super::{PathType, PathWorld};

/// The 26 neighbours in vanilla's order, as offsets.
const MOVES: [(i32, i32, i32); 26] = [
    // The six faces: south, west, east, north, up, down.
    (0, 0, 1),
    (-1, 0, 0),
    (1, 0, 0),
    (0, 0, -1),
    (0, 1, 0),
    (0, -1, 0),
    // Edges up, then down.
    (0, 1, 1),
    (-1, 1, 0),
    (1, 1, 0),
    (0, 1, -1),
    (0, -1, 1),
    (-1, -1, 0),
    (1, -1, 0),
    (0, -1, -1),
    // Flat edges.
    (1, 0, -1),
    (1, 0, 1),
    (-1, 0, -1),
    (-1, 0, 1),
    // Corners up, then down.
    (1, 1, -1),
    (1, 1, 1),
    (-1, 1, -1),
    (-1, 1, 1),
    (1, -1, -1),
    (1, -1, 1),
    (-1, -1, -1),
    (-1, -1, 1),
];

/// The bit of an offset in a set of the 27 cells around a node.
fn bit(x: i32, y: i32, z: i32) -> u32 {
    1 << ((x + 1) * 9 + (y + 1) * 3 + (z + 1))
}

/// Every cell that shares some but not all of the move's axes: all of them
/// must be passable before a diagonal move.
fn required((x, y, z): (i32, i32, i32)) -> u32 {
    let mut set = 0;
    for dx in [0, x] {
        for dy in [0, y] {
            for dz in [0, z] {
                set |= bit(dx, dy, dz);
            }
        }
    }
    set & !(bit(0, 0, 0) | bit(x, y, z))
}

impl<W: PathWorld + ?Sized> Ctx<'_, W> {
    pub(super) fn fly_neighbours(&mut self, at: u32, out: &mut Vec<u32>) {
        let pos = self.s.nodes.node(at).pos;
        let mut passable = 0u32;
        for step in MOVES {
            let (x, y, z) = step;
            let found = self.fly_node(offset(pos, x, y, z));
            if found == NONE {
                continue;
            }
            let node = *self.s.nodes.node(found);
            if node.malus >= 0.0 {
                passable |= bit(x, y, z);
            }
            let need = required(step);
            if !node.closed && passable & need == need {
                out.push(found);
            }
        }
    }

    fn fly_node(&mut self, pos: BlockPos) -> u32 {
        let kind = self.kind_at(pos);
        let cost = self.malus(kind);
        if cost < 0.0 {
            return NONE;
        }
        let i = self.s.nodes.get(pos);
        let node = self.s.nodes.node_mut(i);
        node.kind = kind;
        node.malus = node.malus.max(cost);
        // Vanilla adds this on every visit, so the cost grows.
        if kind == PathType::Walkable {
            node.malus += 1.0;
        }
        i
    }

    fn can_start_flying(&mut self, pos: BlockPos) -> bool {
        let kind = self.kind_at(pos);
        self.malus(kind) >= 0.0
    }

    pub(super) fn fly_start(&mut self) -> u32 {
        let [x, y, z] = self.mover.pos;
        let start_y = if self.mover.can_float && self.mover.in_water {
            let mut start = floor(y);
            while self.block(containing(x, f64::from(start), z)).water {
                start += 1;
            }
            start
        } else {
            floor(y + 0.5)
        };
        let start = containing(x, f64::from(start_y), z);
        if !self.can_start_flying(start)
            && let Some(found) = self.fly_candidate()
        {
            return self.start_node(found);
        }
        self.start_node(start)
    }

    fn fly_candidate(&mut self) -> Option<BlockPos> {
        let (mut min, mut max) = self.bounds();
        let size: [f64; 3] = std::array::from_fn(|a| max[a] - min[a]);
        if size.iter().sum::<f64>() / 3.0 >= 1.0 {
            let y = self.mob_pos().y;
            let corners = [(min[0], min[2]), (min[0], max[2]), (max[0], min[2])];
            return corners
                .into_iter()
                .chain([(max[0], max[2])])
                .map(|(x, z)| containing(x, f64::from(y), z))
                .find(|&c| self.can_start_flying(c));
        }
        for axis in 0..3 {
            let pad = (f64::from(1.1_f32) - size[axis]).max(0.0);
            min[axis] -= pad;
            max[axis] += pad;
        }
        let low = containing(min[0], min[1], min[2]);
        let high = containing(max[0], max[1], max[2]);
        let mut random = LegacyRandom::new(self.mover.seed.cast_signed());
        (0..10)
            .map(|_| {
                let x = low.x + random.next_int_bounded(high.x - low.x + 1);
                let y = low.y + random.next_int_bounded(high.y - low.y + 1);
                let z = low.z + random.next_int_bounded(high.z - low.z + 1);
                BlockPos { x, y, z }
            })
            .find(|&c| self.can_start_flying(c))
    }
}
