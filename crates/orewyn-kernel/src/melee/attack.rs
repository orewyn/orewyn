//! A swing at another player: whether it may happen, and the blows it deals.

use orewyn_shared::world::physics::Aabb;

use crate::model::{EquipmentSlot, GameMode};

use crate::kernel::combat::{
    self, AttackState, Cause, CombatData, Source, Swing, in_sweep_range, sweep_damage,
};
use crate::kernel::combat::{Attribute, Living, Modify};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

use super::blow::{Blow, Push};
use super::mace;

impl State {
    /// Whether a player may hurt another one, wherever it is.
    pub(super) fn may_hurt(&mut self, attacker: EntityId, target: EntityId) -> bool {
        let Some(world) = self.members.get(&attacker).cloned() else {
            return false;
        };
        let mode = self.mode_of(attacker);
        attacker != target
            && !self.deaths.is_dead(attacker)
            && mode != GameMode::Spectator
            && self.members.get(&target) == Some(&world)
            && !self.pvp_forbids(Some(attacker), target, &world)
    }

    /// Whether a swing of `attacker` may hit `target`.
    fn may_attack(&mut self, attacker: EntityId, target: EntityId) -> bool {
        self.may_hurt(attacker, target) && self.in_reach(attacker, target)
    }

    /// The attack packet of a player. `since` is its cooldown at the packet, when the
    /// action waited for the plugins.
    pub(crate) fn melee_attack(
        &mut self,
        attacker: EntityId,
        (target, head): (u64, bool),
        seq: Option<u64>,
    ) {
        let queued: Option<Option<u64>> = seq.and_then(|s| self.melee.swings.remove(&s));
        self.note_click(attacker, target, true);
        if self.deflect(attacker, EntityId(target)) || self.swat_bullet(attacker, EntityId(target))
        {
            let tick = self.tick;
            self.fighter(attacker).reset = Some(tick);
            return;
        }
        if self.boat_of(attacker, target).is_some() {
            let since = queued.unwrap_or_else(|| self.since_reset(attacker));
            self.attack_boat(attacker, target, since);
            return;
        }
        if self.is_cart(attacker, target) {
            let since = queued.unwrap_or_else(|| self.since_reset(attacker));
            self.attack_cart(attacker, target, since);
            return;
        }
        if self.attack_crystal(attacker, EntityId(target))
            || self.attack_knot(attacker, EntityId(target))
            || self.attack_placed(attacker, EntityId(target))
            || self.attack_mob(attacker, (EntityId(target), head), queued)
        {
            return;
        }
        let target = self.players.values().copied().find(|p| p.0 == target);
        let (Some(target), Some(data)) = (target, self.player_settings.combat.clone()) else {
            return;
        };
        if !self.may_attack(attacker, target) {
            return;
        }
        self.sync_held(attacker);
        let since = queued.unwrap_or_else(|| self.since_reset(attacker));
        let victim = self.fighter(target).living.clone();
        if let Some(blow) = self.swing_at(&data, attacker, (target, &victim), since) {
            self.strike(blow);
        }
        let tick = self.tick;
        self.fighter(attacker).reset = Some(tick);
    }

    /// The blow of a swing, with the sweep that follows it.
    pub(crate) fn swing_at(
        &mut self,
        data: &CombatData,
        attacker: EntityId,
        (target, victim): (EntityId, &Living),
        since: Option<u64>,
    ) -> Option<Blow> {
        let at = *self.activity.positions.get(&attacker)?;
        let on_ground = self.bodies.get(&attacker).is_some_and(|b| b.on_ground);
        let sprinting = self
            .bodies
            .get(&attacker)
            .is_some_and(|b| b.stance.sprinting);
        let held = self.item_in(attacker, EquipmentSlot::MainHand);
        let weapon = held.as_deref().and_then(combat::weapon);
        let enchantments = self.enchantments_in(attacker, EquipmentSlot::MainHand);
        let in_water = self.in_water(attacker);
        let fighter = self.fighter(attacker);
        let living = fighter.living.clone();
        let fall_distance = fighter.peak.map_or(0.0, |p| (p - at.y).max(0.0));
        let speed_sq = fighter.speed_sq;
        let (base_damage, changes) = self.attack_damage(attacker);
        // ponytail: climbing and riding do not stop a critical; add them with a ladder
        // query in `Physics` and with mounts (#215).
        let state = AttackState {
            attacker: &living,
            base_damage,
            changes: &changes,
            base_knockback: 0.0,
            weapon: weapon.as_ref(),
            enchantments: &enchantments,
            ticks_since_reset: since.map_or(u32::MAX, |t| u32::try_from(t).unwrap_or(u32::MAX)),
            sprinting,
            on_ground,
            fall_distance,
            climbing: false,
            in_water,
            riding: false,
            horizontal_speed_sq: speed_sq,
            movement_speed: walking_speed(&living),
        };
        let mut swing = combat::swing(data, &state, victim)?;
        let wielded = self.wielded(attacker, held.as_deref());
        let mace = held.as_deref() == Some("minecraft:mace");
        let gliding = self.bodies.get(&attacker).is_some_and(|b| b.stance.gliding);
        let smash = mace && fall_distance > mace::SMASH_FALL && !gliding;
        if smash {
            let bonus = mace::smash_bonus(data, &enchantments, fall_distance);
            swing.damage += bonus * if swing.critical { 1.5 } else { 1.0 };
        }
        let kind = if smash { "mace_smash" } else { "player_attack" };
        let source = Source {
            armor_effectiveness: swing.armor_effectiveness,
            disable_blocking_seconds: swing.disable_blocking_seconds,
            ..Source::melee(data.kind(kind)?, Cause::Player, at.block())
        };
        let sweep = if swing.sweep {
            self.sweep(data, attacker, target, &state, &swing, source)
        } else {
            Vec::new()
        };
        Some(Blow {
            attacker: Some(attacker),
            push: (swing.knockback > 0.0).then_some(Push {
                power: f64::from(swing.knockback),
                yaw: at.yaw,
            }),
            critical: swing.critical.then_some(false),
            stops_sprint: swing.sprint_knockback,
            exhausts: true,
            weapon: wielded,
            sweep,
            ..Blow::new(target, source, swing.damage)
        })
    }

    /// The blows on the players around the target of a sweeping swing.
    fn sweep(
        &mut self,
        data: &CombatData,
        attacker: EntityId,
        target: EntityId,
        state: &AttackState<'_>,
        swing: &Swing,
        source: Source,
    ) -> Vec<Blow> {
        let (Some((from, ..)), Some((_, hit, _))) = (self.box_of(attacker), self.box_of(target))
        else {
            return Vec::new();
        };
        let area = |b: Aabb| combat::Aabb {
            min: b.min.into(),
            max: b.max.into(),
        };
        let others: Vec<EntityId> = self.players.values().copied().collect();
        let mut blows = Vec::new();
        for other in others {
            if other == target || !self.may_attack(attacker, other) {
                continue;
            }
            let Some((at, body, _)) = self.box_of(other) else {
                continue;
            };
            if !in_sweep_range(from.block(), area(hit), area(body), at.block()) {
                continue;
            }
            let living = self.fighter(other).living.clone();
            let damage = sweep_damage(data, state, swing, &living);
            blows.push(Blow {
                attacker: Some(attacker),
                push: Some(Push {
                    power: combat::ATTACK_DEFAULT,
                    yaw: from.yaw,
                }),
                ..Blow::new(other, source, damage)
            });
        }
        blows
    }
}

/// The movement speed attribute with its effects, which bounds a sweep.
#[expect(clippy::cast_possible_truncation, reason = "as Java casts")]
fn walking_speed(living: &Living) -> f32 {
    living.effects.modify(Attribute::MovementSpeed, 0.1) as f32
}
