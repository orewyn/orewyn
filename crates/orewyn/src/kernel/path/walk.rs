//! The neighbours of a walking node (`WalkNodeEvaluator`).

use orewyn_shared::world::BlockPos;

use super::ctx::{Ctx, containing, offset};
use super::nodes::NONE;
use super::{PathType, PathWorld};

/// North, east, south, west: the order of `Direction.Plane.HORIZONTAL`.
const STEPS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];

/// What stays the same while the neighbours of one node are looked for.
#[derive(Clone, Copy)]
struct From {
    floor: f64,
    kind: PathType,
    step: (i32, i32),
}

/// Types whose collision shape a mob can be partly inside.
const fn partial(kind: PathType) -> bool {
    matches!(
        kind,
        PathType::Fence | PathType::DoorWoodClosed | PathType::DoorIronClosed
    )
}

impl<W: PathWorld + ?Sized> Ctx<'_, W> {
    pub(super) fn walk_neighbours(&mut self, at: u32, out: &mut Vec<u32>) {
        let pos = self.s.nodes.node(at).pos;
        let above = self.kind_at(offset(pos, 0, 1, 0));
        let kind = self.kind_at(pos);
        let jump = if self.malus(above) >= 0.0 && kind != PathType::Sticky {
            super::ctx::floor(f64::from(self.mover.step_height.max(1.0)))
        } else {
            0
        };
        let floor = self.floor_level(pos);
        let mut sides = [NONE; 4];
        for (side, step) in sides.iter_mut().zip(STEPS) {
            let from = From { floor, kind, step };
            *side = self.accept(offset(pos, step.0, 0, step.1), jump, from);
            if self.neighbour_ok(*side, at) {
                out.push(*side);
            }
        }
        for (i, step) in STEPS.into_iter().enumerate() {
            let next = (i + 1) % 4;
            if self.diagonal_open(at, sides[i], sides[next]) {
                let other = STEPS[next];
                let to = offset(pos, step.0 + other.0, 0, step.1 + other.1);
                let found = self.accept(to, jump, From { floor, kind, step });
                if found != NONE {
                    let node = self.s.nodes.node(found);
                    if !node.closed && node.kind != PathType::WalkableDoor && node.malus >= 0.0 {
                        out.push(found);
                    }
                }
            }
        }
    }

    fn neighbour_ok(&self, neighbour: u32, current: u32) -> bool {
        if neighbour == NONE {
            return false;
        }
        let node = self.s.nodes.node(neighbour);
        !node.closed && (node.malus >= 0.0 || self.s.nodes.node(current).malus < 0.0)
    }

    fn diagonal_open(&self, from: u32, first: u32, second: u32) -> bool {
        if first == NONE || second == NONE {
            return false;
        }
        let from = self.s.nodes.node(from);
        let (a, b) = (self.s.nodes.node(first), self.s.nodes.node(second));
        if a.pos.y > from.pos.y || b.pos.y > from.pos.y {
            return false;
        }
        let door = PathType::WalkableDoor;
        if a.kind == door || b.kind == door {
            return false;
        }
        if self.mover.width > 1.0 && (a.malus > 0.0 || b.malus > 0.0) {
            return false;
        }
        let posts = a.kind == PathType::Fence && b.kind == PathType::Fence;
        let between = posts && self.mover.width < 0.5;
        (a.pos.y < from.pos.y || a.malus >= 0.0 || between)
            && (b.pos.y < from.pos.y || b.malus >= 0.0 || between)
    }

    /// The height of the floor a mob stands on in the cell `pos`.
    fn floor_level(&mut self, pos: BlockPos) -> f64 {
        if self.mover.can_float && self.block(pos).water {
            return f64::from(pos.y) + 0.5;
        }
        let below = offset(pos, 0, -1, 0);
        f64::from(below.y) + self.block(below).top
    }

    /// `findAcceptedNode`: where a step towards `to` ends, or `NONE`.
    fn accept(&mut self, to: BlockPos, jump: i32, from: From) -> u32 {
        let jump_height = f64::from(self.mover.step_height).max(1.125);
        if self.floor_level(to) - from.floor > jump_height {
            return NONE;
        }
        let kind = self.kind_at(to);
        let cost = self.malus(kind);
        let mut best = if cost >= 0.0 {
            self.costed(to, kind, cost)
        } else {
            NONE
        };
        if partial(from.kind)
            && best != NONE
            && self.s.nodes.node(best).malus >= 0.0
            && !self.reaches_clear(best)
        {
            best = NONE;
        }
        if kind == PathType::Walkable {
            return best;
        }
        let unusable = best == NONE || self.s.nodes.node(best).malus < 0.0;
        let jumpable = jump > 0
            && (kind != PathType::Fence || self.mover.can_walk_over_fences)
            && !matches!(
                kind,
                PathType::UnpassableRail | PathType::DropDown | PathType::PowderSnow
            );
        if unusable && jumpable {
            self.jump_on(to, jump, from)
        } else if kind == PathType::Water && !self.mover.can_float {
            self.sink(to, best)
        } else if kind == PathType::Open {
            self.fall(to)
        } else if partial(kind) && best == NONE {
            let i = self.s.nodes.get(to);
            let node = self.s.nodes.node_mut(i);
            (node.closed, node.kind, node.malus) = (true, kind, kind.default_malus());
            i
        } else {
            best
        }
    }

    fn costed(&mut self, pos: BlockPos, kind: PathType, cost: f32) -> u32 {
        let i = self.s.nodes.get(pos);
        let node = self.s.nodes.node_mut(i);
        node.kind = kind;
        node.malus = node.malus.max(cost);
        i
    }

    fn blocked(&mut self, pos: BlockPos) -> u32 {
        let i = self.s.nodes.get(pos);
        let node = self.s.nodes.node_mut(i);
        (node.kind, node.malus) = (PathType::Blocked, -1.0);
        i
    }

    /// `tryJumpOn`.
    fn jump_on(&mut self, to: BlockPos, jump: i32, from: From) -> u32 {
        let up = self.accept(offset(to, 0, 1, 0), jump - 1, from);
        if up == NONE || self.mover.width >= 1.0 {
            return up;
        }
        let node = *self.s.nodes.node(up);
        if !matches!(node.kind, PathType::Open | PathType::Walkable) {
            return up;
        }
        let x = f64::from(to.x - from.step.0) + 0.5;
        let z = f64::from(to.z - from.step.1) + 0.5;
        let half = f64::from(self.mover.width) / 2.0;
        let low = self.floor_level(containing(x, f64::from(to.y + 1), z)) + 0.001;
        let high = f64::from(self.mover.height) + self.floor_level(node.pos) - 0.002;
        if self.collides([x - half, low, z - half], [x + half, high, z + half]) {
            NONE
        } else {
            up
        }
    }

    /// `tryFindFirstNonWaterBelow`: the lowest water cell of the column.
    fn sink(&mut self, from: BlockPos, mut best: u32) -> u32 {
        let mut pos = offset(from, 0, -1, 0);
        while pos.y > self.world.min_y() {
            let kind = self.kind_at(pos);
            if kind != PathType::Water {
                break;
            }
            best = self.costed(pos, kind, self.malus(kind));
            pos.y -= 1;
        }
        best
    }

    /// `tryFindFirstGroundNodeBelow`: where a drop from `from` lands.
    fn fall(&mut self, from: BlockPos) -> u32 {
        let mut pos = offset(from, 0, -1, 0);
        while pos.y >= self.world.min_y() {
            if from.y - pos.y > self.mover.max_fall {
                return self.blocked(pos);
            }
            let kind = self.kind_at(pos);
            if kind != PathType::Open {
                let cost = self.malus(kind);
                return if cost >= 0.0 {
                    self.costed(pos, kind, cost)
                } else {
                    self.blocked(pos)
                };
            }
            pos.y -= 1;
        }
        self.blocked(from)
    }

    /// `canReachWithoutCollision`: sweeps the mob's box towards the node.
    fn reaches_clear(&mut self, to: u32) -> bool {
        let pos = self.s.nodes.node(to).pos;
        let (mut min, mut max) = self.bounds();
        let size = [max[0] - min[0], max[1] - min[1], max[2] - min[2]];
        let goal = [pos.x, pos.y, pos.z];
        let mut delta = [0.0; 3];
        for axis in 0..3 {
            delta[axis] = f64::from(goal[axis]) - self.mover.pos[axis] + size[axis] / 2.0;
        }
        let length = delta.iter().map(|d| d * d).sum::<f64>().sqrt();
        let steps = super::ctx::floor((length / (size.iter().sum::<f64>() / 3.0)).ceil());
        let scale = 1.0 / f64::from(steps);
        (1..=steps).all(|_| {
            for axis in 0..3 {
                min[axis] += delta[axis] * scale;
                max[axis] += delta[axis] * scale;
            }
            !self.collides(min, max)
        })
    }
}
