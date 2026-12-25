//! Mobs that walk: each tick `vanilla:physics` moves them on, as it moves players
//! ([ADR i0206](../../../../../docs/adr/i0206-living-entities-on-physics.md)).
//!
//! `ponytail:` on the tick thread and in no replay, as loose entities are; they do not push
//! each other. Upgrade path: a system for each region on the pool.

use crate::kernel::entities::Role;
use std::sync::Arc;

use orewyn_shared::world::physics::{Build, MoveEffects, Mover};

use super::sizes::living_size;
use super::walkers::{FLYERS, WALKERS};
use crate::kernel::movement::Loaded;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{Effect, Effects};

/// The walkers that swim, as `AbstractFish` of 26.4.1: they flop and suffocate out of
/// water.
const FISH: [&str; 4] = ["cod", "pufferfish", "salmon", "tropical_fish"];

/// The walkers that move by jets and suffocate out of water, as `Squid` of 26.4.1.
pub(super) const SQUIDS: [&str; 2] = ["glow_squid", "squid"];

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
    let mut body = Mover::at(build, position);
    body.swims = FISH.contains(&name);
    body.drifts = SQUIDS.contains(&name);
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

impl State {
    /// Moves the mobs that a player keeps active, in the order of their IDs.
    pub(crate) fn tick_living(&mut self) {
        let mut active = self.entities.all.with(Role::Living);
        active.retain(|id| {
            let e = self.entities.all.get(id);
            e.is_some_and(|e| e.vehicle.is_none() && self.simulates(e))
        });
        for id in active {
            self.step_living(id);
        }
    }

    fn step_living(&mut self, id: EntityId) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        // A world with no blocks or no physics holds things where they are.
        let Some(chunks) = self.chunks.get(&e.world) else {
            return;
        };
        let Some(physics) = chunks.providers.physics.as_ref().map(Arc::clone) else {
            return;
        };
        let Some(body) = &mut e.living else { return };
        // What others changed since the last tick: a move, a push.
        (body.pos, body.velocity) = (e.position, e.velocity);
        [body.yaw, body.pitch] = e.rotation;
        body.effects = move_effects(&e.wounds.effects);
        let mut drive = body.drive.unwrap_or_default();
        if !body.swims && !e.kind.info().is_some_and(|k| FLYERS.contains(&k.name)) {
            drive.flight = None;
        }
        let from = body.pos[1];
        physics.live(&Loaded(Some(chunks)), body, drive);
        // A chicken flaps as it falls, as `Chicken.aiStep`.
        let flaps = e.kind.info().is_some_and(|k| k.name == "chicken");
        if flaps && !body.on_ground && body.velocity[1] < 0.0 {
            body.velocity[1] *= 0.6;
        }
        (e.position, e.velocity) = (body.pos, body.velocity);
        e.on_ground = body.on_ground;
        let drop = from - e.position[1];
        self.mob_fell(id, drop);
    }
}
