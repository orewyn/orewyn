//! The A* of `PathFinder`, and the checks `PathNavigation.createPath` makes
//! before it.

use orewyn_shared::world::BlockPos;

use super::ctx::{Ctx, offset};
use super::nodes::{NONE, distance, manhattan};
use super::scratch::{Scratch, Target};
use super::{Mode, Path, PathNode, PathRequest, PathWorld};

/// The least distance from the node to a target; each target remembers the
/// closest node it has seen.
fn heuristic(targets: &mut [Target], at: BlockPos, node: u32) -> f32 {
    let mut least = f32::MAX;
    for target in targets {
        let d = distance(at, target.pos);
        if d < target.best_distance {
            (target.best_distance, target.best) = (d, node);
        }
        least = least.min(d);
    }
    least
}

/// Finds a path for one request, or `None` where vanilla would return no
/// path: no target, below the world, or a mob that cannot move now.
pub fn find_path<W: PathWorld + ?Sized>(
    world: &W,
    request: &PathRequest,
    scratch: &mut Scratch,
) -> Option<Path> {
    let mover = &request.mover;
    let mut ctx = Ctx::new(world, mover, scratch);
    let able = match mover.mode {
        Mode::Walk | Mode::Climb => mover.on_ground || mover.in_water,
        Mode::Swim => mover.can_breach || mover.in_water,
        Mode::Fly => true,
    };
    if !able || request.targets.is_empty() || mover.pos[1] < f64::from(world.min_y()) {
        return None;
    }
    for &wanted in &request.targets {
        let pos = if ctx.walks() {
            ctx.surface(wanted)
        } else {
            wanted
        };
        if ctx.s.targets.iter().all(|t| t.pos != pos) {
            ctx.s.targets.push(Target {
                pos,
                best: NONE,
                best_distance: f32::MAX,
                reached: false,
            });
        }
    }
    let start = match mover.mode {
        Mode::Walk | Mode::Climb => ctx.walk_start(),
        Mode::Swim => ctx.swim_start(),
        Mode::Fly => ctx.fly_start(),
    };
    ctx.run(start, request.reach);
    let mut path = ctx.best_path()?;
    if mover.mode == Mode::Climb {
        path.climb_to = request.targets.first().copied();
    }
    Some(path)
}

impl<W: PathWorld + ?Sized> Ctx<'_, W> {
    /// `GroundPathNavigation.findSurfacePosition`.
    fn surface(&mut self, mut pos: BlockPos) -> BlockPos {
        if self.block(pos).air {
            let mut down = offset(pos, 0, -1, 0);
            while down.y >= self.world.min_y() && self.block(down).air {
                down.y -= 1;
            }
            if down.y >= self.world.min_y() {
                return offset(down, 0, 1, 0);
            }
            down.y = pos.y + 1;
            while down.y <= self.world.max_y() && self.block(down).air {
                down.y += 1;
            }
            pos = down;
        }
        while pos.y <= self.world.max_y() && self.block(pos).solid {
            pos.y += 1;
        }
        pos
    }

    fn run(&mut self, start: u32, reach: i32) {
        let from = self.s.nodes.node(start).pos;
        let h = heuristic(&mut self.s.targets, from, start);
        self.s.nodes.node_mut(start).f = h;
        self.s.nodes.push(start);
        let limit = self.mover.max_length();
        let max_visited = super::ctx::floor(f64::from(limit * 16.0));
        #[allow(
            clippy::cast_possible_truncation,
            clippy::cast_precision_loss,
            reason = "vanilla's int times float, truncated"
        )]
        let max_visited = (max_visited as f32 * self.mover.visit_factor) as i64;
        #[allow(clippy::cast_precision_loss, reason = "a reach is a few blocks")]
        let reach = reach as f32;
        let mut count = 0i64;
        let mut neighbours = std::mem::take(&mut self.s.neighbours);
        loop {
            count += 1;
            if count >= max_visited {
                break;
            }
            let Some(current) = self.s.nodes.pop() else {
                break;
            };
            self.s.visited += 1;
            let node = self.s.nodes.node_mut(current);
            node.closed = true;
            let node = *node;
            let mut reached = false;
            for target in &mut self.s.targets {
                if manhattan(node.pos, target.pos) <= reach {
                    target.reached = true;
                    reached = true;
                }
            }
            if reached {
                break;
            }
            if distance(node.pos, from) >= limit {
                continue;
            }
            neighbours.clear();
            match self.mover.mode {
                Mode::Walk | Mode::Climb => self.walk_neighbours(current, &mut neighbours),
                Mode::Swim => self.swim_neighbours(current, &mut neighbours),
                Mode::Fly => self.fly_neighbours(current, &mut neighbours),
            }
            for &next in &neighbours {
                self.relax(current, next, limit);
            }
        }
        self.s.neighbours = neighbours;
    }

    fn relax(&mut self, current: u32, next: u32, limit: f32) {
        let from = *self.s.nodes.node(current);
        let node = self.s.nodes.node_mut(next);
        let step = distance(from.pos, node.pos);
        node.walked = from.walked + step;
        let g = from.g + step + node.malus;
        let open = node.heap != NONE;
        if node.walked < limit && (!open || g < node.g) {
            node.parent = current;
            node.g = g;
            let pos = node.pos;
            let f = g + heuristic(&mut self.s.targets, pos, next) * 1.5;
            if open {
                self.s.nodes.change_cost(next, f);
            } else {
                self.s.nodes.node_mut(next).f = f;
                self.s.nodes.push(next);
            }
        }
    }

    /// The shortest path to a reached target, else the one that ends nearest.
    /// Ties go to the earlier target.
    fn best_path(&self) -> Option<Path> {
        let any = self.s.targets.iter().any(|t| t.reached);
        let paths = self
            .s
            .targets
            .iter()
            .filter(|t| t.reached == any && t.best != NONE)
            .map(|t| self.path_to(t));
        if any {
            paths.min_by_key(|p| p.nodes.len())
        } else {
            paths.min_by(|a, b| {
                a.distance
                    .total_cmp(&b.distance)
                    .then(a.nodes.len().cmp(&b.nodes.len()))
            })
        }
    }

    fn path_to(&self, target: &Target) -> Path {
        let mut nodes = Vec::new();
        let mut at = target.best;
        while at != NONE {
            let node = self.s.nodes.node(at);
            nodes.push(PathNode {
                pos: node.pos,
                kind: node.kind,
                malus: node.malus,
            });
            at = node.parent;
        }
        nodes.reverse();
        let end = self.s.nodes.node(target.best).pos;
        Path {
            nodes,
            target: target.pos,
            reached: target.reached,
            distance: manhattan(end, target.pos),
            climb_to: None,
        }
    }
}
