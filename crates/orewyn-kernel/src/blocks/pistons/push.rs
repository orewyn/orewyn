//! What moving blocks do to the entities in their way.

use std::collections::BTreeMap;
use std::sync::Arc;

use orewyn_shared::world::behaviour::{BlockView, Side};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::Push;
use super::geometry::{along, at, out_of, step, swept};
use super::met::Met;
use super::shape::{boxes, origin, pushing_state};
use super::stands::Stands;
use crate::kernel::chunks::WorldChunks;
use crate::kernel::store::EntityId;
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
    fn shift(&self, met: &mut Met<'_>, body: Aabb, motion: [f64; 3]) {
        let motion = met.limit(motion);
        let moved = if met.ghost {
            motion
        } else {
            let blocks = Blocks(self.chunks);
            let by = motion.into();
            <[f64; 3]>::from(self.physics.collide(&blocks, body, by, 0.0, met.on_ground))
        };
        for (position, moved) in met.position.iter_mut().zip(moved) {
            *position += moved;
        }
        met.pushed = true;
    }

    /// What this block does to an entity that it may meet.
    fn meet(&self, met: &mut Met<'_>, slime: bool, honey: bool) {
        self.collide(met, slime);
        if honey {
            self.carry(met);
        }
    }

    /// Around all that this block can meet: its way, and what honey carries.
    fn area(&self, honey: bool) -> Option<Aabb> {
        let delta = f64::from(self.push.progress - self.push.moving.progress);
        let ways = self
            .boxes
            .iter()
            .map(|b| b.expanded(along(self.way, delta).into()));
        let carried = honey.then(|| self.carried());
        ways.chain(carried).reduce(|a, b| Aabb {
            min: std::array::from_fn(|i| at(a.min.into(), i).min(at(b.min.into(), i))).into(),
            max: std::array::from_fn(|i| at(a.max.into(), i).max(at(b.max.into(), i))).into(),
        })
    }

    /// Where what honey carries is.
    fn carried(&self) -> Aabb {
        let top = self.boxes.iter().map(|b| b.max.y).fold(0.0, f64::max);
        let [x, y, z] = origin(&self.push);
        Aabb {
            min: [x, top, z].into(),
            max: [x + 1.0, y + CARRIES, z + 1.0].into(),
        }
    }

    fn collide(&self, met: &mut Met<'_>, bounce: bool) {
        let body = met.body();
        let delta = f64::from(self.push.progress - self.push.moving.progress);
        let reached = |b: &Aabb| {
            let area = swept(*b, self.way, delta);
            area.intersects(&body).then(|| out_of(area, self.way, body))
        };
        let near = |b: &Aabb| b.expanded(along(self.way, delta).into()).intersects(&body);
        if !self.boxes.iter().any(near) {
            return;
        }
        if bounce {
            let (axis, sign) = step(self.way);
            if let Some(v) = met.velocity.get_mut(axis) {
                *v = sign;
            }
        }
        let far = self.boxes.iter().filter_map(reached).fold(0.0, f64::max);
        if far <= 0.0 {
            return;
        }
        self.shift(met, body, along(self.way, far.min(delta) + GAP));
        if !self.push.moving.extending && self.push.moving.source {
            self.leave_base(met, delta);
        }
    }

    /// An entity that a returning head drew into its base goes back out.
    fn leave_base(&self, met: &mut Met<'_>, delta: f64) {
        let body = met.body();
        let low = self.push.pos.map(f64::from);
        let base = Aabb {
            min: low.into(),
            max: low.map(|v| v + 1.0).into(),
        };
        if !base.intersects(&body) {
            return;
        }
        let back = self.way.opposite();
        let shared = Aabb {
            min: std::array::from_fn(|a| at(body.min.into(), a).max(at(base.min.into(), a))).into(),
            max: std::array::from_fn(|a| at(body.max.into(), a).min(at(base.max.into(), a))).into(),
        };
        let whole = out_of(base, back, body) + GAP;
        if (whole - (out_of(base, back, shared) + GAP)).abs() < GAP {
            self.shift(met, body, along(back, whole.min(delta) + GAP));
        }
    }

    /// Honey carries what stands on it, sideways: whatever has its centre above the block.
    ///
    /// `ponytail:` vanilla also carries what the block supports past its edge. Upgrade path:
    /// the supporting block of entity physics.
    fn carry(&self, met: &mut Met<'_>) {
        let body = met.body();
        let [x, _, z] = origin(&self.push);
        let above = self.carried();
        let [ex, _, ez] = *met.position;
        let over = (x..=x + 1.0).contains(&ex) && (z..=z + 1.0).contains(&ez);
        if met.on_ground && over && above.intersects(&body) {
            let delta = f64::from(self.push.progress - self.push.moving.progress);
            self.shift(met, body, along(self.way, delta));
        }
    }
}

impl State {
    /// Pushes the mobs, loose entities and armour stands that the moving blocks of a world
    /// meet.
    ///
    /// `ponytail:` only items, orbs, mobs and armour stands; players' clients push
    /// themselves. Falling blocks, carts, boats and other entities stay. Upgrade path: the sizes of every entity
    /// type, with entity physics.
    pub(crate) fn push_by_pistons(&mut self, world: &str, pushes: &[Push]) {
        let Some(chunks) = self.chunks.get(world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        // What one block moved an entity counts against what the next may.
        let mut shifted: BTreeMap<EntityId, [f64; 3]> = BTreeMap::new();
        let mut stands = Stands::default();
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
            let Some(area) = mover.area(honey) else {
                continue;
            };
            for id in self.entities.all.near(world, &area) {
                let before = shifted.get(&id).copied().unwrap_or_default();
                let Some(entity) = self.entities.all.get_mut(&id) else {
                    continue;
                };
                let Some(mut met) = Met::new(entity, before) else {
                    continue;
                };
                mover.meet(&mut met, slime, honey);
                shifted.insert(id, met.moved);
                let hit = met.pushed;
                entity.pushed |= hit;
            }
            stands.meet(chunks, push.pos, |met| mover.meet(met, slime, honey));
        }
        self.keep_stands(world, stands);
    }
}
