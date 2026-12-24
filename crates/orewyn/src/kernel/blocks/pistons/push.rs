//! What moving blocks do to the entities in their way (`moveCollidedEntities`,
//! `moveStuckEntities`).

use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Pos, Side};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::Push;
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

/// The axis and the sign of a direction.
const fn step(side: Side) -> (usize, f64) {
    match side {
        Side::Down => (1, -1.0),
        Side::Up => (1, 1.0),
        Side::North => (2, -1.0),
        Side::South => (2, 1.0),
        Side::West => (0, -1.0),
        Side::East => (0, 1.0),
    }
}

/// `amount` along a direction.
fn along(side: Side, amount: f64) -> [f64; 3] {
    let (axis, sign) = step(side);
    let mut out = [0.0; 3];
    if let Some(v) = out.get_mut(axis) {
        *v = sign * amount;
    }
    out
}

fn at(corner: [f64; 3], axis: usize) -> f64 {
    corner.get(axis).copied().unwrap_or_default()
}

/// The slab that the face of `area` sweeps when it goes `amount` towards `side`.
fn swept(mut area: Aabb, side: Side, amount: f64) -> Aabb {
    let (axis, sign) = step(side);
    let face = if sign > 0.0 {
        at(area.max, axis)
    } else {
        at(area.min, axis) - amount
    };
    if let (Some(low), Some(high)) = (area.min.get_mut(axis), area.max.get_mut(axis)) {
        (*low, *high) = (face, face + amount);
    }
    area
}

/// How far a body in `body` is from being out of `area` towards `side`.
fn out_of(area: Aabb, side: Side, body: Aabb) -> f64 {
    let (axis, sign) = step(side);
    if sign > 0.0 {
        at(area.max, axis) - at(body.min, axis)
    } else {
        at(body.max, axis) - at(area.min, axis)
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

    /// Honey carries what stands on it, sideways.
    fn carry(&self, e: &mut Entity, body: Aabb) {
        let top = self.boxes.iter().map(|b| at(b.max, 1)).fold(0.0, f64::max);
        let Some(first) = self.boxes.first() else {
            return;
        };
        let [x, z] = [at(first.min, 0), at(first.min, 2)];
        let above = Aabb {
            min: [x, top, z],
            max: [x + 1.0, top - 1.0 + CARRIES, z + 1.0],
        };
        if e.on_ground && above.intersects(&body) {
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
    let short = if push.progress > 0.25 {
        "true"
    } else {
        "false"
    };
    registry.state_id(
        "minecraft:piston_head",
        &[("facing", facing), ("short", short), ("type", kind)],
    )
}

/// The boxes of the block where it is now.
fn boxes(physics: &dyn Physics, state: u32, push: &Push, pos: Pos) -> Vec<Aabb> {
    let moving = push.moving;
    let progress = f64::from(moving.progress);
    let from = if moving.extending {
        progress - 1.0
    } else {
        1.0 - progress
    };
    let offset = along(moving.facing, from);
    let origin: [f64; 3] = std::array::from_fn(|a| f64::from(at_block(pos, a)) + at(offset, a));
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
                boxes: boxes(&*physics, state, push, push.pos),
                chunks,
                physics: &*physics,
            };
            let name = chunks
                .registry()
                .and_then(|r| r.block_name(push.moving.state));
            let slime = name == Some("minecraft:slime_block");
            let honey = name == Some("minecraft:honey_block") && step(way).0 != 1;
            let here = self.entities.all.values_mut();
            for e in here.filter(|e| e.world == world && e.loose.is_some()) {
                let body = body_of(e);
                mover.collide(e, body, slime);
                if honey {
                    mover.carry(e, body_of(e));
                }
            }
        }
    }
}
