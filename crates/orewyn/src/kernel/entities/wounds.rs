//! Hits on the vanilla mobs that act: health, knockback, panic, death and what it drops, as
//! `LivingEntity.hurtServer` and `die` of 26.4.1. The stages of a hit are those of players
//! ([`crate::kernel::combat`]).
//!
//! `ponytail:` only the swing of a player hurts, no plugin hears of the damage, and no kill is
//! counted. Upgrade path: the damage event for every living entity, then projectiles,
//! explosions, the surroundings and the statistics (#931).

use orewyn_shared::world::game_rules::MOB_DROPS;
use orewyn_shared::world::ticks::TickRandom;

mod loot;

use super::sizes::living_size;
use crate::kernel::combat::{ATTACK_EXHAUSTION, Living, Stance, Traits};
use crate::kernel::melee::{Blow, Struck, velocity_of};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::Deed;
use crate::model::{GameMode, Hurt};

/// The ticks for which a hurt animal runs, as long as vanilla remembers the damage.
const PANIC: u8 = 40;
/// The ticks from the death to the removal of the body.
const DEATH: u8 = 20;
/// The entity events of a death, and of the smoke when the body goes.
const DIES: i8 = 3;
const POOF: i8 = 60;
const SALT: u64 = 0x0064_6965;

/// What hits left of a mob.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Wounds {
    /// Its health; `None` for one that was never hurt.
    pub health: Option<f32>,
    invulnerable: u32,
    last_hurt: f32,
    /// The ticks for which it still runs.
    panic: u8,
    /// The ticks since it died.
    dead: Option<u8>,
}

impl Wounds {
    pub(crate) const fn is_dying(&self) -> bool {
        self.dead.is_some()
    }

    pub(crate) const fn panics(&self) -> bool {
        self.panic > 0
    }
}

/// A mob that a swing can hit.
struct Target {
    world: String,
    living: Living,
    position: [f64; 3],
    on_ground: bool,
}

impl State {
    /// The attack packet on a mob. Returns whether `target` is one that can be hurt.
    #[expect(
        clippy::option_option,
        reason = "not queued, or queued with a full cooldown, which is `None`"
    )]
    pub(crate) fn attack_mob(
        &mut self,
        attacker: EntityId,
        target: EntityId,
        queued: Option<Option<u64>>,
    ) -> bool {
        let Some(mob) = self.mob_at(target) else {
            return false;
        };
        let mode = self.mode_of(attacker);
        let Some((width, height, _)) = self.entities.all.get(&target).and_then(|e| {
            let size = living_size(e.kind.info()?.name)?;
            let scale = if e.life.is_baby() { 0.5 } else { 1.0 };
            Some((f64::from(size.0) * scale, f64::from(size.1) * scale, size.2))
        }) else {
            return true;
        };
        let may = mode != GameMode::Spectator
            && !self.deaths.is_dead(attacker)
            && self.members.get(&attacker) == Some(&mob.world)
            && self.reaches_box(attacker, mob.position, width, height);
        let Some(data) = self.player_settings.combat.clone().filter(|_| may) else {
            return true;
        };
        self.sync_held(attacker);
        let since = queued.unwrap_or_else(|| self.since_reset(attacker));
        if let Some(blow) = self.swing_at(&data, attacker, (target, &mob.living), since) {
            self.wound(&data, mob, &blow);
        }
        self.melee_swung(attacker);
        true
    }

    /// The living entity that `target` is, if it is a mob that can be hurt now.
    fn mob_at(&self, target: EntityId) -> Option<Target> {
        let e = self.entities.all.get(&target)?;
        if e.owner.is_some() || e.steered || e.wounds.is_dying() {
            return None;
        }
        let mobs = self.chunks.get(&e.world)?.providers.mobs.as_ref()?;
        let max = mobs.health(e.kind.info()?.name)?;
        let mut living = Living::new(max, Traits::default());
        living.health = e.wounds.health.map_or(max, |h| h.min(max));
        living.invulnerable_ticks = e.wounds.invulnerable;
        living.last_hurt = e.wounds.last_hurt;
        Some(Target {
            world: e.world.clone(),
            living,
            position: e.position,
            on_ground: e.on_ground,
        })
    }

    /// Applies a blow that reached a mob.
    fn wound(&mut self, data: &crate::kernel::combat::CombatData, mut mob: Target, blow: &Blow) {
        let difficulty = self.difficulty_of(&mob.world);
        let stance = Stance {
            position: mob.position,
            head_yaw: 0.0,
            raised_shield: None,
        };
        let Some(hit) = mob
            .living
            .prepare(data, blow.source, blow.amount, &stance, difficulty)
        else {
            return;
        };
        let outcome = mob.living.apply(data, &hit);
        if !outcome.success {
            return;
        }
        let struck = Struck {
            at: mob.position,
            on_ground: mob.on_ground,
            resistance: 0.0,
        };
        let velocity = velocity_of(blow, &struck, outcome.knockback, blow.push);
        let dies = mob.living.is_dead();
        let Some(e) = self.entities.all.get_mut(&blow.target) else {
            return;
        };
        e.wounds = Wounds {
            health: Some(mob.living.health),
            invulnerable: mob.living.invulnerable_ticks,
            last_hurt: mob.living.last_hurt,
            panic: PANIC,
            dead: dies.then_some(0),
        };
        e.life.love = 0;
        if let Some(velocity) = velocity {
            (e.velocity, e.pushed) = (velocity, true);
        }
        let kind = data.damage_type(blow.source.kind);
        let smash = kind.is_some_and(|t| t.name == "mace_smash");
        let hurt = Hurt {
            kind: kind.map_or_else(String::new, |t| format!("minecraft:{}", t.name)),
            attacker: blow.attacker.map(|a| a.0),
            critical: blow.critical,
        };
        self.tracking.hurt(blow.target, hurt);
        if let Some(attacker) = blow.attacker {
            self.exhaust(attacker, ATTACK_EXHAUSTION);
            if blow.stops_sprint {
                self.body(attacker).stance.sprinting = false;
            }
        }
        self.wear_weapon(blow);
        if let Some(attacker) = blow.attacker.filter(|_| smash) {
            self.after_smash(attacker, blow.target, (mob.position, mob.on_ground));
        }
        if dies {
            self.kill_mob(blow.target, blow.attacker);
        }
    }

    /// The death of a mob: its animation starts, its lead and what it drops come off.
    fn kill_mob(&mut self, id: EntityId, killer: Option<EntityId>) {
        let Some(e) = self.entities.all.get_mut(&id) else {
            return;
        };
        if let Some(body) = &mut e.living {
            body.drive = None;
        }
        let (world, position, baby) = (e.world.clone(), e.position, e.life.is_baby());
        let riders = e.riders.clone();
        let kind = e.kind.info().map(|i| format!("minecraft:{}", i.name));
        self.tracking.status(world.clone(), id, DIES);
        if let Some((killer, kind)) = killer.zip(kind) {
            self.deed(killer, || Deed::Killed(kind));
        }
        self.release(id);
        // A body is not saved, so nothing may stay on it.
        for rider in riders {
            self.entities.get_off(rider);
        }
        // Babies leave nothing.
        if baby || !self.rules_of(&world).bool(MOB_DROPS) {
            return;
        }
        for stack in self.mob_loot(&world, id, killer) {
            self.drop_from_mob(&world, position, stack);
        }
        let mut random = TickRandom::new(&[self.tick, SALT, id.0]);
        self.award_experience(&world, position, 1 + random.next_below(3));
    }

    /// Counts the invulnerability and the panic down, and takes away the bodies of the dead.
    pub(crate) fn tick_wounds(&mut self) {
        let hurt: Vec<EntityId> = self
            .entities
            .all
            .iter()
            .filter(|(_, e)| e.wounds.health.is_some() && self.simulates(e))
            .map(|(&id, _)| id)
            .collect();
        for id in hurt {
            let Some(e) = self.entities.all.get_mut(&id) else {
                continue;
            };
            let wounds = &mut e.wounds;
            wounds.invulnerable = wounds.invulnerable.saturating_sub(1);
            wounds.panic = wounds.panic.saturating_sub(1);
            wounds.dead = wounds.dead.map(|t| t.saturating_add(1));
            if wounds.dead.is_some_and(|t| t >= DEATH) {
                let world = e.world.clone();
                self.tracking.status(world, id, POOF);
                self.remove_entity(id);
            }
        }
    }
}
