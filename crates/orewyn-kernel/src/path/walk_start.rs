//! Where a walking search starts.

use orewyn_shared::world::BlockPos;

use super::ctx::{Ctx, containing, floor};
use super::{PathType, PathWorld};

impl<W: PathWorld + ?Sized> Ctx<'_, W> {
    /// The y of the cell a walker starts in.
    fn walk_start_y(&mut self) -> i32 {
        let mover = self.mover;
        let [x, y, z] = mover.pos;
        let mut start = floor(y);
        if self.in_lava_it_walks() {
            while self.block(containing(x, f64::from(start), z)).kind == PathType::Lava {
                start += 1;
            }
            start - 1
        } else if mover.can_float && mover.in_water {
            while self.block(containing(x, f64::from(start), z)).water {
                start += 1;
            }
            start - 1
        } else if mover.on_ground {
            floor(y + 0.5)
        } else {
            let mut pos = containing(x, y + 1.0, z);
            while pos.y > self.world.min_y() {
                start = pos.y;
                pos.y -= 1;
                let below = self.block(pos);
                if !below.air && !below.land {
                    break;
                }
            }
            start
        }
    }

    pub(super) fn walk_start(&mut self) -> u32 {
        let y = self.walk_start_y();
        let at = BlockPos {
            y,
            ..self.mob_pos()
        };
        if !self.can_start_walking(at) {
            let (min, max) = self.bounds();
            for (x, z) in [
                (min[0], min[2]),
                (min[0], max[2]),
                (max[0], min[2]),
                (max[0], max[2]),
            ] {
                let corner = containing(x, f64::from(y), z);
                if self.can_start_walking(corner) {
                    return self.start_node(corner);
                }
            }
        }
        self.start_node(at)
    }

    fn can_start_walking(&mut self, pos: BlockPos) -> bool {
        let kind = self.kind_at(pos);
        kind != PathType::Open && self.malus(kind) >= 0.0
    }

    /// The node at `pos` with its own type and cost.
    pub(super) fn start_node(&mut self, pos: BlockPos) -> u32 {
        let kind = self.kind_at(pos);
        let malus = self.malus(kind);
        let i = self.s.nodes.get(pos);
        let node = self.s.nodes.node_mut(i);
        node.kind = kind;
        node.malus = malus;
        i
    }
}
