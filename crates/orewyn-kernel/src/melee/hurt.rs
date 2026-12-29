//! A blow that lands: who is hurt, and whether it waits for the plugins.

use orewyn_shared::world::game_rules::{
    DROWNING_DAMAGE, FALL_DAMAGE, FIRE_DAMAGE, FREEZE_DAMAGE, GameRules,
};

use crate::model::GameMode;

use crate::kernel::combat::{Cause, CombatData, DamageKind, DamageTag, PendingHit, Source, Stance};
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::blow::{Blow, OnHit, Projectile};

/// The event of a player that is about to be hurt.
pub(super) const DAMAGE: &str = "orewyn:player/damage";
/// The event of a mob that is about to be hurt.
pub(crate) const MOB_DAMAGE: &str = "orewyn:world/entity-damage";

impl State {
    /// What `attacker` threw or shot hits `target`, from the way `velocity`. Returns whether
    /// it can hurt the target now: not one that turns it away.
    pub(crate) fn projectile_hit(&mut self, target: EntityId, hit: &Projectile) -> bool {
        self.projectile_hit_then(target, hit, OnHit::default())
    }

    /// The same for a hit that does more than damage, once it counts.
    pub(crate) fn projectile_hit_then(
        &mut self,
        target: EntityId,
        hit: &Projectile,
        on_hit: OnHit,
    ) -> bool {
        let mob = self.mob_at(target);
        let player = self.activity.positions.get(&target).map(Position::block);
        let Some(at) = player.or_else(|| mob.as_ref().map(|m| m.position)) else {
            return false;
        };
        // The entity tells a spectral arrow apart, which hits as an arrow.
        let arrow = on_hit
            .arrow
            .and_then(|a| self.entities.all.get(&EntityId(a.entity)));
        let thrown = arrow.and_then(|e| e.kind.info()).map(|k| k.name);
        let turned = thrown.or(hit.direct);
        if turned.is_some_and(|kind| self.turns_away(target, kind)) {
            return false;
        }
        let [vx, _, vz] = hit.velocity;
        let behind = [at[0] - vx, at[1], at[2] - vz];
        let data = self.player_settings.combat.as_ref();
        let Some(kind) = data.and_then(|d| d.kind(hit.kind)) else {
            return false;
        };
        let source = Source {
            cause: match hit.attacker {
                Some(a) if self.members.contains_key(&a) => Cause::Player,
                Some(_) => Cause::Mob,
                None => Cause::Environment,
            },
            position: Some(behind),
            direct: hit.direct,
            zero_knocks_back: hit.knocks_back,
            arrow: on_hit.arrow,
            ..Source::environment(kind)
        };
        let mut blow = Blow::new(target, source, hit.amount);
        blow.attacker = hit.attacker;
        blow.shove = hit.shove;
        blow.on_hit = on_hit;
        self.strike_if_hurts(blow)
    }

    /// The landing of a thrown pearl costs its thrower 5 health and ends their fall.
    pub(crate) fn pearl_landed(&mut self, player: EntityId) {
        self.fighter(player).peak = None;
        self.exposure(player).fallen = 0.0;
        self.harm(player, "ender_pearl", 5.0);
    }

    /// Deals a blow: now, or after the plugins decided when one watches.
    pub(crate) fn strike(&mut self, mut blow: Blow) {
        if let Some(mob) = self.mob_at(blow.target) {
            if let Some(data) = self.player_settings.combat.clone() {
                self.wound(&data, mob, &blow);
            }
        } else {
            blow.slayer = self.slayer(blow.attacker);
            if self.watched(DAMAGE) {
                self.melee.asked.push(blow);
            } else {
                self.land(&blow, None);
            }
        }
    }

    /// Deals a blow to a player or a mob, and says whether it counts.
    pub(crate) fn strike_if_hurts(&mut self, blow: Blow) -> bool {
        if let Some(mob) = self.mob_at(blow.target) {
            let data = self.player_settings.combat.clone();
            return data.is_some_and(|data| self.wound(&data, mob, &blow));
        }
        let hurts = self.prepare_blow(&blow).is_some();
        self.strike(blow);
        hurts
    }

    /// Hurts a player by its surroundings, through the same event and stages as a hit.
    pub(crate) fn harm(&mut self, player: EntityId, kind: &str, amount: f32) {
        let data = self.player_settings.combat.as_ref();
        if let Some(kind) = data.and_then(|d| d.kind(kind)) {
            self.strike(Blow::new(player, Source::environment(kind), amount));
        }
    }

    /// The hit of a blow against the target as it is now.
    pub(super) fn prepare_blow(&mut self, blow: &Blow) -> Option<PendingHit> {
        if self.deaths.is_dead(blow.target) {
            return None;
        }
        let data = self.player_settings.combat.clone()?;
        let at = *self.activity.positions.get(&blow.target)?;
        let mode = self
            .worlds
            .client_of(blow.target)
            .map(|c| c.mode)
            .unwrap_or_default();
        let equipment = self.equipment_of(blow.target);
        let raised = self.raised_shield(blow.target);
        let tick = self.tick;
        let world = self.members.get(&blow.target)?.clone();
        // Every way one player hurts another ends here: arrows, blasts, thorns.
        if self.pvp_forbids(blow.attacker, blow.target, &world)
            || spared(&self.rules_of(&world), &data, blow.source.kind)
        {
            return None;
        }
        let difficulty = self.difficulty_of(&world);
        let fighter = self.fighter(blow.target);
        fighter.living.equipment = equipment;
        fighter.living.traits.invulnerable =
            matches!(mode, GameMode::Creative | GameMode::Spectator);
        let stance = Stance {
            position: at.block(),
            head_yaw: at.yaw,
            raised_shield: raised.map(|since| u32::try_from(tick - since).unwrap_or(u32::MAX)),
        };
        fighter
            .living
            .prepare(&data, blow.source, blow.amount, &stance, difficulty)
    }
}

/// Whether a game rule turns off this kind of damage for players.
fn spared(rules: &GameRules, data: &CombatData, kind: DamageKind) -> bool {
    [
        (DROWNING_DAMAGE, DamageTag::IsDrowning),
        (FALL_DAMAGE, DamageTag::IsFall),
        (FIRE_DAMAGE, DamageTag::IsFire),
        (FREEZE_DAMAGE, DamageTag::IsFreezing),
    ]
    .into_iter()
    .any(|(rule, tag)| !rules.bool(rule) && data.is(kind, tag))
}
