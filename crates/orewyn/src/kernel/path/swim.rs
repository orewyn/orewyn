//! Swimming (`SwimNodeEvaluator`).

use orewyn_shared::world::BlockPos;

use super::ctx::{Ctx, containing, offset};
use super::nodes::NONE;
use super::table::pack;
use super::{PathType, PathWorld};

/// Down, up, north, south, west, east: the order of `Direction.values()`.
const FACES: [(i32, i32, i32); 6] = [
    (0, -1, 0),
    (0, 1, 0),
    (0, 0, -1),
    (0, 0, 1),
    (-1, 0, 0),
    (1, 0, 0),
];
/// North, east, south, west as indexes into `FACES`.
const AROUND: [usize; 4] = [2, 5, 3, 4];

impl<W: PathWorld + ?Sized> Ctx<'_, W> {
    pub(super) fn swim_start(&mut self) -> u32 {
        let (min, _) = self.bounds();
        self.s.nodes.get(containing(min[0], min[1] + 0.5, min[2]))
    }

    pub(super) fn swim_neighbours(&mut self, at: u32, out: &mut Vec<u32>) {
        let pos = self.s.nodes.node(at).pos;
        let mut faces = [NONE; 6];
        for (face, (x, y, z)) in faces.iter_mut().zip(FACES) {
            *face = self.swim_node(offset(pos, x, y, z));
            if *face != NONE && !self.s.nodes.node(*face).closed {
                out.push(*face);
            }
        }
        for i in 0..4 {
            let (first, second) = (AROUND[i], AROUND[(i + 1) % 4]);
            let open = |f: u32| f != NONE && self.s.nodes.node(f).malus >= 0.0;
            if open(faces[first]) && open(faces[second]) {
                let (a, b) = (FACES[first], FACES[second]);
                let found = self.swim_node(offset(pos, a.0 + b.0, 0, a.2 + b.2));
                if found != NONE && !self.s.nodes.node(found).closed {
                    out.push(found);
                }
            }
        }
    }

    fn swim_node(&mut self, pos: BlockPos) -> u32 {
        let kind = self.swim_kind(pos);
        let wanted = kind == PathType::Water || self.mover.can_breach && kind == PathType::Breach;
        let cost = self.malus(kind);
        if !wanted || cost < 0.0 {
            return NONE;
        }
        let dry = self.block(pos).dry;
        let i = self.s.nodes.get(pos);
        let node = self.s.nodes.node_mut(i);
        node.kind = kind;
        node.malus = node.malus.max(cost);
        if dry {
            node.malus += 8.0;
        }
        i
    }

    fn swim_kind(&mut self, pos: BlockPos) -> PathType {
        let key = pack(pos);
        if let Some(i) = self.s.kinds.get(key) {
            return PathType::ALL[i as usize];
        }
        let kind = self.swim_box_kind(pos);
        self.s.kinds.insert(key, kind as u32);
        kind
    }

    fn swim_box_kind(&mut self, pos: BlockPos) -> PathType {
        let (width, height) = self.size;
        let mut last = pos;
        for dx in 0..width {
            for dy in 0..height {
                for dz in 0..width {
                    last = offset(pos, dx, dy, dz);
                    let block = self.block(last);
                    if block.dry && block.air && self.block(offset(last, 0, -1, 0)).water {
                        return PathType::Breach;
                    }
                    if !block.water {
                        return PathType::Blocked;
                    }
                }
            }
        }
        if self.block(last).water {
            PathType::Water
        } else {
            PathType::Blocked
        }
    }
}
