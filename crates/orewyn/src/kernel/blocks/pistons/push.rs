//! What moving blocks do to the entities in their way (`moveCollidedEntities`,
//! `moveStuckEntities`).

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Pos, Side};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::Push;
use super::geometry::{along, at, out_of, step, swept};
use crate::kernel::chunks::WorldChunks;
use crate::kernel::drops::size_of;
use crate::kernel::entities::Entity;
use crate::kernel::tick::State;

/// How much further than the block an entity is moved.
const GAP: f64 = 0.01;
/// How high above honey an entity is still carried.
const CARRIES: f64 = 1.500_001;

struct Blocks<'a>(&'a WorldChunks);

impl BlockReader for Blocks<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.0.state([x, y, z])
    }
}

/// One moving block on its way, ready to meet entities.
struct Mover<'a> {
    push: Push,
    way: Side,
    boxes: Vec<Aabb>,
    chunks: &'a WorldChunks,
    physics: &'a dyn Physics,
}

impl Mover<'_> {
    /// Moves an entity, which blocks may stop.
    fn shift(&self, e: &mut Entity, body: Aabb, motion: [f64; 3]) {
        let moved = self
            .physics
            .collide(&Blocks(self.chunks), body, motion, 0.0, e.on_ground);
        for (position, moved) in e.position.iter_mut().zip(moved) {
            *position += moved;
        }
        e.pushed = true;
    }

    fn collide(&self, e: &mut Entity, body: Aabb, bounce: bool) {
        let delta = f64::from(self.push.progress - self.push.moving.progress);
        let reached = |b: &Aabb| {
            let area = swept(*b, self.way, delta);
            area.intersects(&body).then(|| out_of(area, self.way, body))
        };
        let near = |b: &Aabb| b.expanded(along(self.way, delta)).intersects(&body);
        if !self.boxes.iter().any(near) {
            return;
        }
        if bounce {
            let (axis, sign) = step(self.way);
            if let Some(v) = e.velocity.get_mut(axis) {
                *v = sign;
            }
        }
        let far = self.boxes.iter().filter_map(reached).fold(0.0, f64::max);
        if far <= 0.0 {
            return;
        }
        self.shift(e, body, along(self.way, far.min(delta) + GAP));
        if !self.push.moving.extending && self.push.moving.source {
            self.leave_base(e, delta);
        }
    }

    /// An entity that a returning head drew into its base goes back out.
    fn leave_base(&self, e: &mut Entity, delta: f64) {
        let body = body_of(e);
        let low = self.push.pos.map(f64::from);
        let base = Aabb {
            min: low,
            max: low.map(|v| v + 1.0),
        };
        if !base.intersects(&body) {
            return;
        }
        let back = self.way.opposite();
        let shared = Aabb {
            min: std::array::from_fn(|a| at(body.min, a).max(at(base.min, a))),
            max: std::array::from_fn(|a| at(body.max, a).min(at(base.max, a))),
        };
        let whole = out_of(base, back, body) + GAP;
        if (whole - (out_of(base, back, shared) + GAP)).abs() < GAP {
            self.shift(e, body, along(back, whole.min(delta) + GAP));
        }
    }

    /// Honey carries what stands on it, sideways: whatever has its centre above the block.
    ///
    /// `ponytail:` vanilla also carries what the block supports past its edge. Upgrade path:
    /// the supporting block of entity physics.
    fn carry(&self, e: &mut Entity, body: Aabb) {
        let top = self.boxes.iter().map(|b| at(b.max, 1)).fold(0.0, f64::max);
        let [x, y, z] = origin(&self.push);
        let above = Aabb {
            min: [x, top, z],
            max: [x + 1.0, y + CARRIES, z + 1.0],
        };
        let [ex, _, ez] = e.position;
        let over = (x..=x + 1.0).contains(&ex) && (z..=z + 1.0).contains(&ez);
        if e.on_ground && over && above.intersects(&body) {
            let delta = f64::from(self.push.progress - self.push.moving.progress);
            self.shift(e, body, along(self.way, delta));
        }
    }
}

/// The box of a loose item or orb.
fn body_of(e: &Entity) -> Aabb {
    let size = e.loose.as_ref().map_or(0.0, size_of);
    Aabb::of_entity(e.position, size, size)
}

/// The state whose shape pushes: a returning piston base pushes as its head.
fn pushing_state(chunks: &WorldChunks, push: &Push) -> Option<u32> {
    let registry = chunks.registry()?;
    let moving = push.moving;
    let name = registry.block_name(moving.state)?;
    if moving.extending || !moving.source || !name.ends_with("piston") {
        return Some(moving.state);
    }
    let facing = registry.state(moving.state)?;
    let facing = facing.pairs().find(|p| p.0 == "facing")?.1;
    let kind = if name.ends_with("sticky_piston") {
        "sticky"
    } else {
        "normal"
    };
    let short = if moving.progress > 0.25 {
        "true"
    } else {
        "false"
    };
    registry.state_id(
        "minecraft:piston_head",
        &[("facing", facing), ("short", short), ("type", kind)],
    )
}

/// Where the block of a push is now.
fn origin(push: &Push) -> [f64; 3] {
    let moving = push.moving;
    let progress = f64::from(moving.progress);
    let from = if moving.extending {
        progress - 1.0
    } else {
        1.0 - progress
    };
    let offset = along(moving.facing, from);
    std::array::from_fn(|a| f64::from(at_block(push.pos, a)) + at(offset, a))
}

/// The boxes of the block where it is now.
fn boxes(physics: &dyn Physics, state: u32, push: &Push) -> Vec<Aabb> {
    let origin = origin(push);
    physics
        .boxes(state)
        .iter()
        .map(|b| b.moved(origin))
        .collect()
}

fn at_block(pos: Pos, axis: usize) -> i32 {
    pos.get(axis).copied().unwrap_or_default()
}

impl State {
    /// Pushes the loose entities that the moving blocks of a world meet.
    ///
    /// `ponytail:` only items and orbs, which the kernel moves; players' clients push
    /// themselves. Falling blocks and the entities that plugins move stay. Upgrade path: the
    /// sizes of every entity type, with entity physics.
    pub(crate) fn push_by_pistons(&mut self, world: &str, pushes: &[Push]) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        let here = self.entities.all.values_mut();
        let mut here: Vec<&mut Entity> = here
            .filter(|e| e.world == world && e.loose.is_some())
            .collect();
        for push in pushes {
            let Some(state) = pushing_state(chunks, push) else {
                continue;
            };
            let way = if push.moving.extending {
                push.moving.facing
            } else {
                push.moving.facing.opposite()
            };
            let mover = Mover {
                push: *push,
                way,
                boxes: boxes(&*physics, state, push),
                chunks,
                physics: &*physics,
            };
            let name = chunks
                .registry()
                .and_then(|r| r.block_name(push.moving.state));
            let slime = name == Some("minecraft:slime_block");
            let honey = name == Some("minecraft:honey_block") && step(way).0 != 1;
            for e in &mut here {
                let body = body_of(e);
                mover.collide(e, body, slime);
                if honey {
                    mover.carry(e, body_of(e));
                }
            }
        }
    }
}
