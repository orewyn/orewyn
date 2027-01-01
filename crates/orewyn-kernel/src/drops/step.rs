//! The flight, merging and end of loose entities in one tick, as vanilla's.

use crate::kernel::entities::Role;
use crate::kernel::item_flow::{Cause, Holder};
use crate::model::item::ItemStack;
use std::sync::Arc;

use orewyn_shared::world::ChunkPos;
use orewyn_shared::world::behaviour::{BlockView, Pos};
use orewyn_shared::world::physics::{Aabb, BlockReader, Physics};

use super::{CONTENT, Content, Loose};
use crate::kernel::chunks::{Near, WorldChunks};
use crate::kernel::entities::Entity;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// The width and height of an item and of an orb.
pub(super) const ITEM: f64 = 0.25;

/// The width and height of a loose entity.
pub(crate) fn size_of(loose: &Loose) -> f64 {
    if matches!(loose.content, Content::Orb(_)) {
        ORB
    } else {
        ITEM
    }
}
const ORB: f64 = 0.5;
/// Ticks after which a loose entity goes.
const LIFE: i32 = 6000;
/// Vanilla's gravity, and drag in the air.
const ITEM_GRAVITY: f64 = 0.04;
const ORB_GRAVITY: f64 = 0.03;
const DRAG: f64 = 0.98;
/// The friction of the ground.
///
/// `ponytail:` that of most blocks; things slide no further on ice. Upgrade path: the
/// friction of the block below, from the physics provider.
const FRICTION: f64 = 0.6;
/// How far an orb is drawn to a player.
const DRAW: f64 = 8.0;
/// The least motion that the physics did not allow, which counts as a collision.
const BLOCKED: f64 = 1.0e-7;

/// The blocks around one entity. It moves within a section or two, so a view that keeps the
/// last one saves a search of the chunk map for each read.
struct Blocks<'a>(Near<'a>);

impl BlockReader for Blocks<'_> {
    fn block(&self, x: i32, y: i32, z: i32) -> Option<u32> {
        self.0.state([x, y, z])
    }
}

#[allow(
    clippy::cast_possible_truncation,
    reason = "a block coordinate; saturates"
)]
pub(crate) fn block_of([x, y, z]: [f64; 3]) -> Pos {
    [x.floor() as i32, y.floor() as i32, z.floor() as i32]
}

/// What the currents add to the velocity of a loose entity where it is.
fn drift(e: &mut Entity, size: f64, blocks: &Blocks<'_>, physics: &dyn Physics) {
    let body = Aabb::of_entity(e.position.into(), size, size);
    let push = <[f64; 3]>::from(physics.current(blocks, body, e.velocity.into()));
    e.velocity = std::array::from_fn(|a| e.velocity[a] + push[a]);
}

/// The currents, gravity, the move and the drag of one tick.
fn fly(e: &mut Entity, orb: bool, chunks: &WorldChunks, physics: &dyn Physics) {
    let state = chunks.state(block_of(e.position));
    let name = state.and_then(|s| chunks.registry()?.block_name(s));
    let fluid = if name == Some("minecraft:lava") {
        Some(0.95)
    } else {
        state.filter(|&s| chunks.is_water(s)).map(|_| 0.99)
    };
    let size = if orb { ORB } else { ITEM };
    let blocks = Blocks(chunks.near());
    drift(e, size, &blocks, physics);
    if let Some(drag) = fluid {
        // A fluid holds things back and lets them rise slowly.
        let [x, y, z] = e.velocity;
        e.velocity = [x * drag, if y < 0.06 { y + 5.0e-4 } else { y }, z * drag];
    } else if !e.no_gravity() {
        e.velocity[1] -= if orb { ORB_GRAVITY } else { ITEM_GRAVITY };
    }
    let body = Aabb::of_entity(e.position.into(), size, size);
    let moved = <[f64; 3]>::from(physics.collide(
        &blocks,
        body,
        e.velocity.into(),
        0.0,
        e.on_ground,
    ));
    let falling = e.velocity[1] < 0.0;
    e.on_ground = false;
    let axes = e.position.iter_mut().zip(&mut e.velocity).zip(moved);
    for (axis, ((position, velocity), moved)) in axes.enumerate() {
        *position += moved;
        if (moved - *velocity).abs() > BLOCKED {
            e.on_ground |= axis == 1 && falling;
            *velocity = 0.0;
        }
    }
    let slide = if e.on_ground { FRICTION * DRAG } else { DRAG };
    e.velocity = [
        e.velocity[0] * slide,
        e.velocity[1] * DRAG,
        e.velocity[2] * slide,
    ];
    // As vanilla, an item looks for currents again at the end of its tick, an orb does not.
    if !orb {
        drift(e, size, &blocks, physics);
    }
}

impl State {
    /// Moves, merges and ends the loose entities that a player keeps active, then lets
    /// players pick them up.
    pub(crate) fn tick_drops(&mut self) {
        let mut active = self.entities.all.with(Role::Loose);
        // In a frozen game nothing moves or ages, but players still pick up.
        let stands = self.ticking.stands();
        active.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| self.keeps_active(e))
        });
        if active.is_empty() {
            return;
        }
        if !stands {
            for &id in &active {
                self.draw_orb(id);
                self.step_loose(id);
            }
            self.merge_drops(&active);
        }
        self.pick_up(&active);
    }

    /// Whether the entity moves and acts in this tick.
    pub(crate) fn simulates(&self, e: &Entity) -> bool {
        !self.ticking.stands() && self.keeps_active(e)
    }

    /// The entities that may be simulated, by world and then in the order of their IDs:
    /// those in the footprints. The caller asks [`State::simulates`] of each.
    pub(crate) fn footprint_entities(&mut self) -> Vec<EntityId> {
        let mut ids = Vec::new();
        for (world, columns) in self.activity.footprint_columns() {
            ids.append(&mut self.entities.all.in_columns(world, columns));
        }
        ids
    }

    /// Whether a player keeps the place of the entity active.
    fn keeps_active(&self, e: &Entity) -> bool {
        let [x, _, z] = block_of(e.position);
        let pos = ChunkPos::of_block(x, z);
        let chunks = self.chunks.get(e.world());
        // Before the set of this tick is made, and in a world with no chunks, it is looked up.
        let marked = chunks.and_then(|c| c.simulated(pos, self.activity.revision()));
        let looked_up = || {
            chunks.is_none_or(|c| c.full_entry(pos).is_some())
                && self.activity.in_footprint(e.world(), x, z)
        };
        debug_assert!(marked.is_none_or(|marked| marked == looked_up()));
        marked.unwrap_or_else(looked_up)
    }

    fn step_loose(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let Some(loose) = &mut e.loose else { return };
        loose.grow_older();
        loose.delay = loose.delay.saturating_sub(1);
        let (age, orb) = (loose.age, matches!(loose.content, Content::Orb(_)));
        let chunks = self.chunks.get(e.world());
        // A world with no blocks or no physics holds things where they are.
        if let Some(chunks) = chunks {
            let physics = chunks.providers.physics.as_ref().map(Arc::clone);
            if let Some(physics) = physics {
                fly(e, orb, chunks, &*physics);
            }
        }
        let uuid = e.uuid;
        if age >= LIFE {
            let holder = Holder::Entity(uuid);
            self.inventories.flow.note(holder, None, Cause::Despawned);
            self.remove_entity(id);
        } else if self.scorch(id) {
            self.destroy_loose(id);
        }
    }

    /// Pulls an orb towards the nearest player within reach.
    fn draw_orb(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get(&id) else {
            return;
        };
        if !matches!(e.loose.as_ref().map(|l| &l.content), Some(Content::Orb(_))) {
            return;
        }
        let towards = self
            .collectors(e.world())
            .map(|(_, _, [x, y, z])| {
                let d = [
                    x - e.position[0],
                    y + super::EYES / 2.0 - e.position[1],
                    z - e.position[2],
                ];
                (d.iter().map(|v| v * v).sum::<f64>().sqrt(), d)
            })
            .filter(|(far, _)| *far < DRAW && *far > 0.0)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        let Some((far, d)) = towards else { return };
        let pull = (1.0 - far / DRAW).powi(2) * 0.1 / far;
        if let Some(e) = self.entities.all.get_mut(&id) {
            for (v, d) in e.velocity.iter_mut().zip(d) {
                *v += d * pull;
            }
        }
    }

    /// Changes how many an item entity holds, and tells the clients that see it.
    pub(crate) fn set_count(&mut self, id: EntityId, count: u8) {
        let held = self
            .entities
            .all
            .get(&id)
            .and_then(|e| e.loose.as_ref()?.item());
        if let Some(mut stack) = held.cloned() {
            stack.count = count;
            self.set_loose_stack(id, stack);
        }
    }

    /// Changes what an item entity holds, and tells the clients that see it.
    pub(crate) fn set_loose_stack(&mut self, id: EntityId, stack: ItemStack) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let Some(loose) = &mut e.loose else { return };
        let value = crate::model::MetadataValue::Item(stack.clone());
        loose.content = Content::Item(stack);
        e.describe(vec![(CONTENT, value)]);
    }
}
