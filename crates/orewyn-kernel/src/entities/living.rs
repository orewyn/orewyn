//! Mobs that walk: each tick `vanilla:physics` moves them on, as it moves players
//! ([ADR-0274](../../../../docs/adr/ADR-0274-living-entities-on-physics.md)).
//!
//! Each body moves on the workers, as it reads only blocks and itself; falls are applied
//! after all moved ([ADR-0552](../../../../docs/adr/ADR-0552-mobs-compute-on-the-workers.md)).
//!
//! `ponytail:` in no replay, as loose entities are.

use crate::kernel::chunks::WorldChunks;
use crate::kernel::entities::{Entity, Role};
use std::sync::Arc;

use orewyn_shared::world::physics::{Aloft, Build, Drive, MoveEffects, Mover, Physics, Swim};

use super::sizes::living_size;
use super::walkers::{CLIMBERS, FLYERS, HOVERERS, LAVA_WALKERS, WADERS, WALKERS, aloft, swim_of};
use crate::kernel::movement::Loaded;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, Effects, MetadataValue};

/// The walkers that move by jets and suffocate out of water, as `Squid` of 26.4.1.
pub(super) const SQUIDS: [&str; 2] = ["glow_squid", "squid"];

/// The metadata index of a spider's flags, whose first bit says that it climbs.
const SPIDER_FLAGS: u8 = 16;

/// The body of a new mob at `position`, if `name`, without `minecraft:`, is a type that walks.
#[must_use]
pub fn walker(name: &str, position: [f64; 3]) -> Option<Mover> {
    let &(_, step) = WALKERS.iter().find(|w| w.0 == name)?;
    let (width, height, eyes) = living_size(name)?;
    let jump = match name {
        "horse" | "skeleton_horse" | "zombie_horse" => 0.7,
        "donkey" | "mule" | "llama" | "trader_llama" => 0.5,
        _ => Build::PLAYER.jump,
    };
    let build = Build {
        width,
        heights: [height; 3],
        eyes: [eyes; 3],
        step,
        jump,
    };
    let mut body = Mover::at(build, position.into());
    body.swim = swim_of(name);
    body.drifts = SQUIDS.contains(&name);
    body.strides = LAVA_WALKERS.contains(&name);
    body.aloft = aloft(name);
    body.clings = CLIMBERS.contains(&name).then_some(false);
    Some(body)
}

/// What the effects of a mob change in how it moves.
fn move_effects(effects: &Effects) -> MoveEffects {
    let level = |effect| u16::try_from(effects.level(effect)).unwrap_or(u16::MAX);
    MoveEffects {
        speed: level(Effect::Speed),
        slowness: level(Effect::Slowness),
        jump_boost: level(Effect::JumpBoost),
        levitation: level(Effect::Levitation),
        slow_falling: level(Effect::SlowFalling) > 0,
        dolphins_grace: level(Effect::DolphinsGrace) > 0,
        weaving: level(Effect::Weaving) > 0,
    }
}

/// Shows the clients of a spider whether it climbs, where they see something else.
fn show_climbing(e: &mut Entity, clings: bool) {
    let flags = MetadataValue::Byte(i8::from(clings));
    let shown = e.metadata.iter().find(|(i, _)| *i == SPIDER_FLAGS);
    if shown.map_or(&MetadataValue::Byte(0), |(_, v)| v) != &flags {
        e.describe(vec![(SPIDER_FLAGS, flags)]);
    }
}

/// One mob to move: what its physics reads of the world, and its own body.
struct Walk<'a> {
    id: EntityId,
    chunks: &'a WorldChunks,
    physics: Arc<dyn Physics>,
    body: Mover,
    drive: Drive,
    flaps: bool,
    /// What its mind chose, before what plugins changed of its speed.
    chosen: Option<Drive>,
}

impl Walk<'_> {
    /// Moves the body; writes nothing else, so that all mobs move at once.
    fn live(&mut self) {
        let body = &mut self.body;
        self.physics
            .live(&Loaded::new(Some(self.chunks)), body, self.drive);
        // The next tick heeds the change anew.
        body.drive = self.chosen.or(body.drive);
        // A blaze, a chicken and a parrot flap as they fall, as vanilla does.
        if self.flaps && !body.on_ground && body.velocity.y < 0.0 {
            body.velocity.y *= 0.6;
        }
    }
}

impl State {
    /// Moves the mobs that a player keeps active: their bodies on the workers, then what
    /// follows from each move here, in the order of their IDs.
    pub(crate) fn tick_living(&mut self) {
        let mut active = self.entities.all.with(Role::Living);
        // What pushes a mob with `NoAI` is never run, so it must not pile up until it has its
        // AI again.
        for id in &active {
            let entity = self.entities.all.get(id);
            let pushed = entity.is_some_and(|e| {
                (e.no_ai || e.is_anchored()) && e.velocity.iter().any(|&v| v != 0.0)
            });
            // `get_mut` marks the mob, which the tick then indexes and publishes again.
            if pushed && let Some(e) = self.entities.all.get_mut(id) {
                e.velocity = [0.0; 3];
            }
        }
        active.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| {
                e.vehicle.is_none() && !e.no_ai && !e.is_anchored() && self.simulates(e)
            }) && !self.is_reined(*id)
        });
        let mut pace = std::mem::take(&mut self.entities.paces.living);
        let mut walks: Vec<Walk<'_>> = active.iter().filter_map(|&id| self.walk(id)).collect();
        self.pool.map_paced(&mut pace, &mut walks, Walk::live);
        let moved: Vec<(EntityId, Mover)> = walks.into_iter().map(|w| (w.id, w.body)).collect();
        self.entities.paces.living = pace;
        for (id, body) in moved {
            self.moved(id, body);
        }
    }

    /// What the physics of one mob needs, if its world has blocks and physics: a world
    /// with neither holds things where they are.
    fn walk(&self, id: EntityId) -> Option<Walk<'_>> {
        let e = self.entities.all.get(&id)?;
        let chunks = self.chunks.get(e.world())?;
        let physics = chunks.providers.physics.clone()?;
        let mut body = Mover::clone(e.living.as_deref()?);
        // What others changed since the last tick: a move, a push.
        (body.pos, body.velocity) = (e.position.into(), e.velocity.into());
        [body.yaw, body.pitch] = e.rotation;
        body.effects = move_effects(&e.wounds.effects);
        body.no_gravity = e.no_gravity();
        body.gravity = e.heeded_gravity();
        let mut drive = body.drive.unwrap_or_default();
        let kind = e.kind.info().map(|k| k.name);
        // One with no mind stays where it is: gravity would take a bat off its ceiling.
        if body.drive.is_none() && kind.is_some_and(|k| HOVERERS.contains(&k)) {
            return None;
        }
        if kind.is_some_and(|k| WADERS.contains(&k)) {
            body.swim = drive.flight.map(|_| Swim::FISH);
        }
        let heeds = body.swim.is_some() || body.aloft != Aloft::Plain;
        if !heeds && !kind.is_some_and(|k| FLYERS.contains(&k)) {
            drive.flight = None;
        }
        let flaps = matches!(kind, Some("blaze" | "chicken" | "parrot"));
        let chosen = body.drive;
        e.heed_speed(&mut drive, chunks.providers.mobs.as_deref());
        Some(Walk {
            id,
            chunks,
            physics,
            body,
            drive,
            flaps,
            chosen,
        })
    }

    fn moved(&mut self, id: EntityId, body: Mover) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        let [from_x, from, from_z] = e.position;
        let walked = e.on_ground && body.on_ground;
        (e.position, e.velocity) = (body.pos.into(), body.velocity.into());
        e.on_ground = body.on_ground;
        let drop = from - e.position[1];
        if let Some(clings) = body.clings {
            show_climbing(e, clings);
        }
        if let Some(own) = &mut e.living {
            **own = body;
        }
        let heard = |e: &&Entity| walked && !self.vibrations.quiet(e.world());
        if let Some(e) = self.entities.all.get(&id).filter(heard) {
            let (world, to) = (e.world().clone(), e.position);
            self.strode(&world, id, [from_x, from, from_z], to);
        }
        self.mob_scratched(id, [from_x, from, from_z]);
        self.mob_fell(id, drop);
    }
}

#[cfg(test)]
mod tests;
