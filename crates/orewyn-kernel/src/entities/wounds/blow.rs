//! A hit that reaches a mob, by a swing, a thrown thing or a blast: health, knockback and panic, as
//! vanilla does. The stages of a hit are those of players ([`crate::kernel::combat`]).
//!
//! `ponytail:` no kill is counted. Upgrade path: the statistics (#931).

use super::death::{Dying, MOB_DEATH};
use super::effects::show;
use super::shape::mob_box;
use super::{ATTACKED, CREDIT, PANIC, Wounds};
use crate::kernel::combat::{ATTACK_EXHAUSTION, CombatData, DamageTag, Living, PendingHit, Stance};
use crate::kernel::entities::Cube;
use crate::kernel::entities::dragon::is_dragon;
use crate::kernel::events::resolve::Resolution;
use crate::kernel::events::wire::DamageCall;
use crate::kernel::hunger::Exertion;
use crate::kernel::melee::{Blow, MOB_DAMAGE, Struck, decide, velocity_of};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hurt};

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
        (target, head): (EntityId, bool),
        queued: Option<Option<u64>>,
    ) -> bool {
        let Some(mob) = self.mob_at(target) else {
            return false;
        };
        let mode = self.mode_of(attacker);
        let Some(body) = self.entities.all.get(&target).and_then(mob_box) else {
            return true;
        };
        let may = mode != GameMode::Spectator
            && !self.deaths.is_dead(attacker)
            && self.members.get(&attacker) == Some(&mob.world)
            && self.reaches_mob(attacker, (target, head), body);
        let Some(data) = self.player_settings.combat.clone().filter(|_| may) else {
            return true;
        };
        self.sync_held(attacker);
        let since = queued.unwrap_or_else(|| self.since_reset(attacker));
        if let Some(mut blow) = self.swing_at(&data, attacker, (target, &mob.living), since) {
            blow.on_hit.head = head;
            self.wound(&data, mob, &blow);
        }
        self.melee_swung(attacker);
        true
    }

    /// The living entity that `target` is, if it is a mob that can be hurt now.
    pub(crate) fn mob_at(&self, target: EntityId) -> Option<Target> {
        let e = self.entities.all.get(&target)?;
        // One whose death waits for the plugins has no health left.
        let waits = e.wounds.health.is_some_and(|h| h <= 0.0);
        if !e.has_body() || e.wounds.is_dying() || waits {
            return None;
        }
        let mobs = self.chunks.get(e.world())?.providers.mobs.as_ref();
        let name = e.kind.info()?.name;
        let max = e.modified("max_health", self.base_max_health(e)?);
        let monster = mobs.and_then(|m| m.monster(name));
        let traits = self.traits_of(name, monster.is_some_and(|m| m.undead));
        let mut living = Living::new(max, traits);
        // Health boost raises the maximum, so the effects come first.
        living.effects.clone_from(&e.wounds.effects);
        let max = living.max_health();
        living.health = e.wounds.health.map_or(max, |h| h.min(max));
        living.absorption = e.wounds.absorption;
        living.invulnerable_ticks = e.wounds.invulnerable;
        living.last_hurt = e.wounds.last_hurt;
        living.equipment = self.mob_protection(e);
        let shell = e.shell_armor() + Cube::of(e).map_or(0.0, Cube::armor);
        let own = monster.map_or(0.0, |m| m.armor) + shell;
        e.changes().protect(&mut living.equipment, own);
        Some(Target {
            world: e.world().clone(),
            living,
            position: e.position,
            on_ground: e.on_ground,
        })
    }

    /// Deals a blow that reached a mob: now, or after the plugins decided when one watches.
    /// Returns whether it counts.
    pub(crate) fn wound(&mut self, data: &CombatData, mut mob: Target, blow: &Blow) -> bool {
        if !self.watched(MOB_DAMAGE) {
            return self.land_wound(data, mob, blow, None);
        }
        let hurts = self.prepare_wound(data, &mut mob, blow).is_some();
        if hurts {
            self.melee.asked.push(blow.clone());
        }
        hurts
    }

    /// The hit of a blow against the mob as it is now.
    pub(crate) fn prepare_wound(
        &mut self,
        data: &CombatData,
        mob: &mut Target,
        blow: &Blow,
    ) -> Option<PendingHit> {
        let difficulty = self.difficulty_of(&mob.world);
        let stance = Stance {
            position: mob.position,
            head_yaw: 0.0,
            raised_shield: None,
        };
        let amount = self.past_shell(blow.target, blow.amount);
        let amount = self.past_scales(blow, amount);
        mob.living
            .prepare(data, blow.source, amount, &stance, difficulty)
    }

    /// Applies a blow to a mob. Returns whether it counted.
    pub(crate) fn land_wound(
        &mut self,
        data: &CombatData,
        mut mob: Target,
        blow: &Blow,
        decided: Option<(&DamageCall, &Resolution)>,
    ) -> bool {
        let Some(mut hit) = self.prepare_wound(data, &mut mob, blow) else {
            return false;
        };
        if let Some((call, res)) = decided {
            decide(&mut hit, call, res);
        }
        self.armor_takes(blow.target, data, blow, &mut hit);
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
        let asks_death = self.watched(MOB_DEATH);
        let Some(e) = self.entities.all.get_mut(&blow.target) else {
            return false;
        };
        // A death that plugins watch waits for them, with no health and alive.
        let asked = dies && asks_death;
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
            foe: blow.attacker.or(e.wounds.foe),
            dark: e.wounds.dark,
            dead: (dies && !asked).then_some(0),
            exposure: e.wounds.exposure,
            effects: mob.living.effects.clone(),
            absorption: mob.living.absorption,
        };
        if !asked {
            show(e, &mob.living);
        }
        e.disturbed();
        let health = mob.living.health;
        let before = e.velocity;
        if let Some(velocity) = velocity.filter(|_| !e.is_anchored() && !is_dragon(e)) {
            (e.velocity, e.pushed) = (velocity, true);
        }
        let kind = data.damage_type(blow.source.kind);
        let smash = !blow.commanded && kind.is_some_and(|t| t.name == "mace_smash");
        let hurt = Hurt {
            kind: kind.map_or_else(String::new, |t| format!("minecraft:{}", t.name)),
            attacker: blow.attacker.map(|a| a.0),
            critical: blow.critical,
        };
        self.tracking.hurt(blow.target, hurt);
        self.tire_attacker(blow);
        self.wear_weapon(blow);
        let taken = outcome.resolved.health + outcome.resolved.absorbed;
        // A mob raises no shield.
        self.hit_deeds(blow, taken, false);
        if let Some(attacker) = blow.attacker.filter(|_| smash) {
            self.after_smash(attacker, blow.target, (mob.position, mob.on_ground));
        }
        self.answer_blow(blow, dies, by_player.then_some(before));
        self.infest(blow.target, &mob.living.effects, health);
        self.on_hit(blow);
        true
    }

    /// The blow costs the attacker food and, after a sprint, stops the sprint.
    fn tire_attacker(&mut self, blow: &Blow) {
        if let Some(attacker) = blow.attacker.filter(|_| blow.exhausts) {
            self.exhaust(attacker, Exertion::Attack, ATTACK_EXHAUSTION);
            if blow.stops_sprint {
                self.body(attacker).stance.sprinting = false;
            }
        }
    }

    /// What a mob that was hit does: a squid that a player hit while it swam at
    /// `swam` squirts ink, and one left alive turns on who struck, if it is one that does. A
    /// sweeping swing goes on to those beside it.
    fn answer_blow(&mut self, blow: &Blow, dies: bool, swam: Option<[f64; 3]>) {
        self.strike_sweep(blow);
        if let Some(velocity) = swam {
            self.squirt(blow.target, velocity);
        }
        if dies && self.watched(MOB_DEATH) {
            let death = Dying {
                id: blow.target,
                killer: blow.attacker,
                last: blow.source,
                blaster: blow.blaster.clone(),
            };
            self.melee.dying.push(death);
        } else if dies {
            self.kill_mob(blow.target, blow.attacker, blow.source);
        } else if let Some(attacker) = blow.attacker {
            self.provoke(blow.target, attacker);
        }
    }
}
