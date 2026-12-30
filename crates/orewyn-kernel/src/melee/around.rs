//! What a sweeping swing and the smash of a mace reach beside their target: players and
//! mobs, as vanilla does.
//!
//! `ponytail:` a mob on the team of the attacker is reached. Upgrade path: ask the teams
//! by the UUID of the mob.

use orewyn_shared::world::physics::Aabb;

use crate::kernel::combat::{
    self, AttackState, CombatData, Source, Swing, in_sweep_range, sweep_damage,
};
use crate::kernel::entities::Entity;
use crate::kernel::entities::dragon::is_dragon;
use crate::kernel::entities::wounds::mob_box;
use crate::kernel::region::Position;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{CombatCommand, PlayerCommand};

use super::blow::{Blow, Push};

/// How much the box of the target of a sweep grows on each side.
const SWEEP: [f64; 3] = [1.0, 0.25, 1.0];
/// How far around the target a smash throws others, and the speed up that it gives.
const SHOCK: f64 = 3.5;
const UP: f64 = 0.7;

impl State {
    /// The box of a player or a mob.
    fn body_of(&self, id: EntityId) -> Option<Aabb> {
        let player = self.box_of(id).map(|(_, body, _)| body);
        player.or_else(|| self.entities.all.get(&id).and_then(mob_box))
    }

    /// The mobs of the world of `attacker` that may touch `area`, without `target` and the
    /// pets of the attacker.
    fn mobs_beside(&mut self, attacker: EntityId, target: EntityId, area: &Aabb) -> Vec<EntityId> {
        let Some(world) = self.members.get(&attacker) else {
            return Vec::new();
        };
        let owner = self.uuid_of(attacker).map(uuid::Uuid::into_bytes);
        let mut near = self.entities.all.near(world, area);
        near.retain(|&id| {
            id != target
                && self.entities.all.get(&id).is_some_and(|e| {
                    !e.tame
                        .is_some_and(|t| !t.is_trust() && Some(t.owner) == owner)
                })
        });
        near
    }

    /// The blows on those around the target of a sweeping swing.
    pub(super) fn sweep(
        &mut self,
        data: &CombatData,
        attacker: EntityId,
        target: EntityId,
        state: &AttackState<'_>,
        swing: &Swing,
        source: Source,
    ) -> Vec<Blow> {
        let (Some((from, ..)), Some(hit)) = (self.box_of(attacker), self.body_of(target)) else {
            return Vec::new();
        };
        let area = |b: Aabb| combat::Aabb {
            min: b.min.into(),
            max: b.max.into(),
        };
        let hit = area(hit);
        let grown = Aabb {
            min: std::array::from_fn::<_, 3, _>(|a| hit.min[a] - SWEEP[a]).into(),
            max: std::array::from_fn::<_, 3, _>(|a| hit.max[a] + SWEEP[a]).into(),
        };
        let blow = |other, damage| Blow {
            attacker: Some(attacker),
            push: Some(Push {
                power: combat::ATTACK_DEFAULT,
                yaw: from.yaw,
                thrust: false,
            }),
            ..Blow::new(other, source, damage)
        };
        let reaches = |body: Aabb, at: [f64; 3]| in_sweep_range(from.block(), hit, area(body), at);
        let players: Vec<EntityId> = self.players.values().copied().collect();
        let mut blows = Vec::new();
        for other in players {
            if other == target || !self.may_attack(attacker, other) {
                continue;
            }
            let Some((at, body, _)) = self.box_of(other) else {
                continue;
            };
            if reaches(body, at.block()) {
                let living = self.fighter(other).living.clone();
                blows.push(blow(other, sweep_damage(data, state, swing, &living)));
            }
        }
        for other in self.mobs_beside(attacker, target, &grown) {
            let body = self.entities.all.get(&other).and_then(mob_box);
            let (Some(body), Some(mob)) = (body, self.mob_at(other)) else {
                continue;
            };
            if reaches(body, mob.position) {
                blows.push(blow(other, sweep_damage(data, state, swing, &mob.living)));
            }
        }
        blows
    }

    /// Deals the blows that follow a swing that counted.
    pub(crate) fn strike_sweep(&mut self, blow: &Blow) {
        for next in &blow.sweep {
            self.strike(next.clone());
        }
    }

    /// Throws those near the target of a smash away from it.
    pub(super) fn shock(
        &mut self,
        attacker: EntityId,
        target: EntityId,
        at: [f64; 3],
        fallen: f64,
    ) {
        let heavy = if fallen > 5.0 { 2.0 } else { 1.0 };
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for other in players {
            if other == target || !self.may_hurt(attacker, other) {
                continue;
            }
            let Some(there) = self.activity.positions.get(&other).map(Position::block) else {
                continue;
            };
            let resistance = self.equipment_of(other).knockback_resistance;
            if let Some(push) = thrown(at, there, heavy * (1.0 - resistance)) {
                let push = CombatCommand::Impulse(push);
                self.send_command(other, PlayerCommand::Combat(push));
            }
        }
        let area = Aabb {
            min: at.map(|v| v - SHOCK).into(),
            max: at.map(|v| v + SHOCK).into(),
        };
        for other in self.mobs_beside(attacker, target, &area) {
            let Some(mob) = self.mob_at(other) else {
                continue;
            };
            let scale = heavy * (1.0 - mob.living.equipment.knockback_resistance);
            let Some(push) = thrown(at, mob.position, scale) else {
                continue;
            };
            let movable = |e: &&mut Entity| !e.is_anchored() && !is_dragon(e);
            if let Some(e) = self.entities.all.get_mut(&other).filter(movable) {
                e.velocity = std::array::from_fn(|a| e.velocity[a] + push[a]);
                e.pushed = true;
                e.disturbed();
            }
        }
    }
}

/// The speed that a smash at `at` adds to what is at `there`; `None` when it stays.
fn thrown(at: [f64; 3], there: [f64; 3], scale: f64) -> Option<[f64; 3]> {
    let [x, y, z]: [f64; 3] = std::array::from_fn(|a| there[a] - at[a]);
    let distance = (x * x + y * y + z * z).sqrt();
    let flat = x.hypot(z);
    if distance > SHOCK || flat == 0.0 {
        return None;
    }
    let power = (SHOCK - distance) * UP * scale;
    (power > 0.0).then(|| [x / flat * power, UP, z / flat * power])
}
