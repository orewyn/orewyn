//! A hit that reaches a mob, by a swing, a thrown thing or a blast: health, knockback and
//! panic, as `LivingEntity.hurtServer` of 26.4.1. The stages of a hit are those of players
//! ([`crate::kernel::combat`]).
//!
//! `ponytail:` no plugin hears of the damage, and no kill is counted. Upgrade path: the
//! damage event for every living entity, then the statistics (#931).

use super::effects::show;
use super::{ATTACKED, CREDIT, PANIC, Wounds, undead};
use crate::kernel::combat::{ATTACK_EXHAUSTION, CombatData, DamageTag, Living, Stance, Traits};
use crate::kernel::entities::Entity;
use crate::kernel::entities::sizes::living_size;
use crate::kernel::hunger::Exertion;
use crate::kernel::melee::{Blow, Struck, velocity_of};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hurt};

/// The width and height of a mob; a baby is half as big.
pub(crate) fn mob_size(e: &Entity) -> Option<(f64, f64)> {
    let (width, height, _) = living_size(e.kind.info()?.name)?;
    let scale = if e.life.is_baby() { 0.5 } else { 1.0 };
    Some((f64::from(width) * scale, f64::from(height) * scale))
}

/// A mob that can be hit.
pub(crate) struct Target {
    pub(crate) world: String,
    pub(crate) living: Living,
    pub(crate) position: [f64; 3],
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
        let Some((width, height)) = self.entities.all.get(&target).and_then(mob_size) else {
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
    pub(crate) fn mob_at(&self, target: EntityId) -> Option<Target> {
        let e = self.entities.all.get(&target)?;
        if e.owner.is_some() || e.steered || e.wounds.is_dying() {
            return None;
        }
        let mobs = self.chunks.get(&e.world)?.providers.mobs.as_ref()?;
        let name = e.kind.info()?.name;
        let max = mobs.health(name, e.tame.is_some())?;
        let monster = mobs.monster(name);
        let traits = Traits {
            inverted_heal_and_harm: undead(name),
            sensitive_to_smite: monster.is_some_and(|m| m.undead),
            ..Traits::default()
        };
        let mut living = Living::new(max, traits);
        // Health boost raises the maximum, so the effects come first.
        living.effects.clone_from(&e.wounds.effects);
        let max = living.max_health();
        living.health = e.wounds.health.map_or(max, |h| h.min(max));
        living.absorption = e.wounds.absorption;
        living.invulnerable_ticks = e.wounds.invulnerable;
        living.last_hurt = e.wounds.last_hurt;
        living.equipment = self.mob_protection(e);
        living.equipment.armor += monster.map_or(0.0, |m| m.armor);
        Some(Target {
            world: e.world.clone(),
            living,
            position: e.position,
            on_ground: e.on_ground,
        })
    }

    /// Applies a blow that reached a mob. Returns whether it counted.
    pub(crate) fn wound(&mut self, data: &CombatData, mut mob: Target, blow: &Blow) -> bool {
        let difficulty = self.difficulty_of(&mob.world);
        let stance = Stance {
            position: mob.position,
            head_yaw: 0.0,
            raised_shield: None,
        };
        let amount = self.past_shell(blow.target, blow.amount);
        let Some(hit) = mob
            .living
            .prepare(data, blow.source, amount, &stance, difficulty)
        else {
            return false;
        };
        let outcome = mob.living.apply(data, &hit);
        if !outcome.success {
            return false;
        }
        let struck = Struck {
            at: mob.position,
            on_ground: mob.on_ground,
            resistance: mob.living.equipment.knockback_resistance,
        };
        let velocity = velocity_of(blow, &struck, outcome.knockback, blow.push);
        let dies = mob.living.is_dead();
        let panics = data.is(blow.source.kind, DamageTag::PanicCauses);
        let by_player = blow.attacker.is_some_and(|a| self.members.contains_key(&a));
        let fights_back = self.fights_back(blow.target);
        let Some(e) = self.entities.all.get_mut(&blow.target) else {
            return false;
        };
        e.wounds = Wounds {
            health: Some(mob.living.health),
            invulnerable: mob.living.invulnerable_ticks,
            last_hurt: mob.living.last_hurt,
            // A mob that fights back does not run from its attacker.
            panic: if panics && !(blow.attacker.is_some() && fights_back) {
                PANIC
            } else {
                e.wounds.panic
            },
            attacked: if blow.attacker.is_some() {
                ATTACKED
            } else {
                e.wounds.attacked
            },
            credit: if by_player { CREDIT } else { e.wounds.credit },
            by: blow.attacker.filter(|_| by_player).or(e.wounds.by),
            dark: e.wounds.dark,
            dead: dies.then_some(0),
            exposure: e.wounds.exposure,
            effects: mob.living.effects.clone(),
            absorption: mob.living.absorption,
        };
        show(e, &mob.living);
        e.life.love = 0;
        let before = e.velocity;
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
        if let Some(attacker) = blow.attacker.filter(|_| blow.exhausts) {
            self.exhaust(attacker, Exertion::Attack, ATTACK_EXHAUSTION);
            if blow.stops_sprint {
                self.body(attacker).stance.sprinting = false;
            }
        }
        self.wear_weapon(blow);
        if let Some(attacker) = blow.attacker.filter(|_| smash) {
            self.after_smash(attacker, blow.target, (mob.position, mob.on_ground));
        }
        self.answer_blow(blow, dies, by_player.then_some(before));
        true
    }

    /// What a mob that was hit does: a squid that a player hit while it swam at
    /// `swam` squirts ink, and one left alive turns on who struck, if it is one that does.
    fn answer_blow(&mut self, blow: &Blow, dies: bool, swam: Option<[f64; 3]>) {
        if let Some(velocity) = swam {
            self.squirt(blow.target, velocity);
        }
        if dies {
            self.kill_mob(blow.target, blow.attacker);
        } else if let Some(attacker) = blow.attacker {
            self.provoke(blow.target, attacker);
        }
    }
}
