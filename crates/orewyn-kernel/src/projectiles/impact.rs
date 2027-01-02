//! What plugins decide about a hit: `orewyn:world/projectile-hit`. The projectile stands where
//! it was until the event is applied; a cancel takes the effects of the hit
//! ([ADR-0581](../../../../docs/adr/ADR-0581-acts-on-entities-and-projectiles-are-held-back.md)).

use orewyn_shared::world::normal;
use orewyn_shared::world::vibrations::Vibration;

use super::{Hit, Shot, Struck, Thrown};
use crate::kernel::entity_acts::{Asking, Intent, PROJECTILE_HIT};
use crate::kernel::events::wire::{EntityAct, Impact};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// What a hit is on.
#[derive(Debug, Clone, Copy)]
pub(crate) enum Met {
    Entity(EntityId),
    Block(Struck),
}

/// What a shot keeps about the plugins and its hits.
#[derive(Debug, Clone, Default)]
pub(crate) struct Wait {
    /// A hit waits for them.
    pub(super) waiting: bool,
    /// What it hit was the head or the neck of an ender dragon.
    pub(super) head: bool,
    /// Those that it flies through because they refused the hit.
    pub(super) passed: Vec<EntityId>,
    /// The mob that threw it back last, which it cannot hit, as vanilla's `lastDeflectedBy`.
    pub(super) thrown_back: Option<EntityId>,
}

/// A hit that is about to happen.
#[derive(Debug)]
pub(crate) enum Impacted {
    Shot {
        id: EntityId,
        world: String,
        /// As it is at the hit.
        shot: Box<Shot>,
        met: Met,
        /// Where it was at the start of its tick.
        before: [f64; 3],
    },
}

/// The side of its block that a way at `velocity` met, 0 (down) to 5 (east).
pub(super) fn face_of(struck: Struck, velocity: [f64; 3]) -> u8 {
    let before = struck.before(velocity);
    let step = [0, 1, 2].map(|a| before[a] - struck.block[a]);
    (0..6)
        .find(|&face| normal(face) == step.into())
        .unwrap_or(1)
}

impl State {
    /// What a shot does where it meets `met`: a mob may throw it back, else it hits.
    pub(super) fn meet(
        &mut self,
        id: EntityId,
        world: &str,
        shot: Box<Shot>,
        met: Met,
        before: [f64; 3],
    ) {
        if let Met::Entity(target) = met
            && self.throws_back(target, self.shot_type(id)).is_some()
        {
            return self.throw_back(id, shot, target);
        }
        let impacted = Impacted::Shot {
            id,
            world: world.to_owned(),
            shot,
            met,
            before,
        };
        if let Some(impacted) = self.ask_impact(impacted) {
            self.do_impact(impacted);
        }
    }

    /// Asks about a hit. Returns it where it happens now.
    pub(super) fn ask_impact(&mut self, impacted: Impacted) -> Option<Impacted> {
        if !self.watched(PROJECTILE_HIT) {
            return Some(impacted);
        }
        let Impacted::Shot { id, .. } = impacted;
        let mut taken = Some(impacted);
        let asked = self.ask_plugins(PROJECTILE_HIT, |st| st.asking_impact(taken.take()?));
        if asked.is_some() {
            return taken;
        }
        if let Some(shot) = self.entities.all.get_mut(&id).and_then(|e| e.shot.as_mut()) {
            shot.wait.waiting = true;
        }
        None
    }

    fn asking_impact(&mut self, impacted: Impacted) -> Option<Asking> {
        let Impacted::Shot {
            id,
            ref world,
            ref shot,
            met,
            ..
        } = impacted;
        let projectile = self.spawned_target(world, id)?;
        let impact = match met {
            Met::Entity(target) => Impact::Entity(self.target_in(world, target.0)?),
            Met::Block(struck) => Impact::Block {
                pos: struck.block,
                face: face_of(struck, shot.flight.velocity),
            },
        };
        let owner = shot.owner.filter(|o| self.members.contains_key(o));
        let act = EntityAct::ProjectileHit {
            projectile,
            shooter: owner.map(|o| self.handles.ensure(o)),
            impact,
        };
        Some(Asking {
            player: None,
            world: world.clone(),
            act,
            intent: Intent::Impact(Box::new(impacted)),
            loot: Vec::new(),
        })
    }

    /// Does what the hit does, to what is still there.
    pub(crate) fn apply_impact(&mut self, impacted: Impacted) -> Result<(), &'static str> {
        let Impacted::Shot { id, ref world, .. } = impacted;
        let there = self.entities.all.get(&id).filter(|e| e.world() == world);
        let waits = there.and_then(|e| e.shot.as_ref());
        if waits.is_none_or(|s| !s.wait.waiting) {
            return Err("the projectile is gone");
        }
        self.do_impact(impacted);
        Ok(())
    }

    /// A refused hit: an entity is flown through, and a block gets nothing of it. An arrow or
    /// a trident stays in the block, and every other thing is gone.
    pub(crate) fn refuse_impact(&mut self, impacted: Impacted) {
        let Impacted::Shot {
            id,
            world,
            mut shot,
            met,
            ..
        } = impacted;
        match met {
            Met::Entity(target) => {
                let waiting = self.entities.all.get_mut(&id).and_then(|e| e.shot.as_mut());
                if let Some(shot) = waiting {
                    shot.wait.waiting = false;
                    shot.wait.passed.push(target);
                }
            }
            Met::Block(_) if shot.arrow.is_some() && self.entities.all.get(&id).is_some() => {
                self.arrow_stuck(&world, &mut shot);
                self.keep_shot(id, shot);
            }
            Met::Block(_) => self.remove_entity(id),
        }
    }

    /// What a hit does.
    pub(super) fn do_impact(&mut self, impacted: Impacted) {
        let Impacted::Shot {
            id,
            world,
            mut shot,
            met,
            before,
        } = impacted;
        let at = self.entities.all.get(&id).map(|e| e.position);
        if let Some(at) = at {
            let block = match met {
                Met::Block(struck) => Some(struck.block),
                Met::Entity(_) => None,
            };
            let through = block.as_slice();
            self.vibrate(&world, Vibration::ProjectileLand, at, shot.owner, through);
        }
        let target = match met {
            Met::Entity(target) => {
                // A shot takes a bullet down, and does with it what it does with any hit.
                self.take_down(target);
                Some(target)
            }
            Met::Block(struck) => {
                self.hit_block(&world, id, struck, &shot);
                None
            }
        };
        if let Some(rocket) = shot.rocket {
            return self.burst_rocket(id, &world, &shot, rocket);
        }
        // Where the hit was, for those that ask which side of a block it met.
        let hit = match met {
            Met::Entity(_) => Hit::Entity(0),
            Met::Block(struck) => Hit::Block(struck),
        };
        match (shot.arrow.is_some(), target) {
            (false, _) if shot.kind.gusts() => {
                return self.wind_charge_hit(id, &shot, hit, target);
            }
            (false, _) if shot.kind == Thrown::SmallFireball => {
                return self.fireball_hit(id, &shot, hit, target);
            }
            (false, _) if shot.kind == Thrown::DragonFireball => {
                return self.dragon_fireball_hit(id, &shot);
            }
            (false, _) if shot.kind == Thrown::ShulkerBullet => {
                return self.bullet_hit(id, &shot, hit, target);
            }
            (false, _) if shot.kind.explodes() => return self.hurting_hit(id, &shot, target),
            (false, _) if shot.kind == Thrown::ExperienceBottle => {
                return self.break_bottle(id, &shot, hit);
            }
            (false, _) => return self.hit(id, &shot, before, target),
            (true, Some(target)) => return self.arrow_hit(id, shot, target),
            (true, None) => self.arrow_stuck(&world, &mut shot),
        }
        self.douse(id, &world, &mut shot, before);
        self.keep_shot(id, shot);
    }
}
