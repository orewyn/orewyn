//! What a charge that meets someone does to them: the damage, the knockback that also comes
//! without it, and the throw off what they ride.

use super::charge::{Charge, Contact};
use crate::kernel::combat::{ATTACK_EXHAUSTION, Cause, CombatData, Source, enchanted};
use crate::kernel::entities::Entity;
use crate::kernel::entities::dragon::is_dragon;
use crate::kernel::hunger::Exertion;
use crate::kernel::melee::blow::{Blow, Push};
use crate::kernel::melee::land::{Struck, velocity_of};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{CombatCommand, EquipmentSlot, Hand, PlayerCommand};

impl State {
    /// Does to `target` what the contact says. Returns whether it did anything.
    pub(super) fn pierce(
        &mut self,
        attacker: EntityId,
        target: EntityId,
        charge: &Charge,
        contact: &Contact,
    ) -> bool {
        let data = self.player_settings.combat.clone();
        let at = self.activity.positions.get(&attacker).copied();
        let (Some(data), Some(at), Some(victim)) = (data, at, self.victim(target)) else {
            return false;
        };
        let Some(blow) = self.thrust(&data, attacker, target, charge) else {
            return false;
        };
        let enchantments = self.enchantments_in(attacker, slot_of(charge.hand));
        let push = contact.knockback.then(|| Push {
            power: f64::from(
                enchantments
                    .iter()
                    .map(|&e| data.enchantments.knockback(e))
                    .sum::<f32>()
                    / 2.0,
            ),
            yaw: at.yaw,
            thrust: true,
        });
        let hurt = contact.damage.is_some_and(|damage| {
            self.strike_if_hurts(Blow {
                push,
                exhausts: true,
                amount: enchanted(&data, &enchantments, &victim, damage),
                ..blow.clone()
            })
        });
        let dismounted = contact.dismount && self.entities.riding.vehicle_of(target).is_some();
        if dismounted {
            self.unmount(target);
        }
        if !hurt && (push.is_some() || dismounted) {
            self.shove(attacker, &Blow { push, ..blow });
        }
        hurt || push.is_some() || dismounted
    }

    /// The blow of a charge, still without damage.
    fn thrust(
        &mut self,
        data: &CombatData,
        attacker: EntityId,
        target: EntityId,
        charge: &Charge,
    ) -> Option<Blow> {
        let at = *self.activity.positions.get(&attacker)?;
        let armor_effectiveness = self
            .enchantments_in(attacker, slot_of(charge.hand))
            .iter()
            .map(|&e| data.enchantments.armor_effectiveness(e))
            .sum();
        let source = Source {
            armor_effectiveness,
            ..Source::melee(data.kind("spear")?, Cause::Player, at.block())
        };
        // Only the main hand wears, as for a swing.
        let weapon = (charge.hand == Hand::Main)
            .then(|| self.wielded(attacker, Some(&charge.item)))
            .flatten();
        Some(Blow {
            attacker: Some(attacker),
            weapon,
            ..Blow::new(target, source, 0.0)
        })
    }

    /// The knockback of a blow that does not hurt, which tires and wears as a hit does.
    pub(super) fn shove(&mut self, attacker: EntityId, blow: &Blow) {
        self.exhaust(attacker, Exertion::Attack, ATTACK_EXHAUSTION);
        self.wear_weapon(blow);
        if let Some(mob) = self.mob_at(blow.target) {
            let struck = Struck {
                at: mob.position,
                on_ground: self
                    .entities
                    .all
                    .get(&blow.target)
                    .is_some_and(|e| e.on_ground),
                resistance: mob.living.equipment.knockback_resistance,
            };
            let velocity = velocity_of(blow, &struck, false, blow.push);
            let movable = |e: &&mut Entity| !e.is_anchored() && !is_dragon(e);
            let entity = self.entities.all.get_mut(&blow.target).filter(movable);
            if let (Some(entity), Some(velocity)) = (entity, velocity) {
                (entity.velocity, entity.pushed) = (velocity, true);
                entity.disturbed();
            }
            return;
        }
        let Some(at) = self.activity.positions.get(&blow.target).copied() else {
            return;
        };
        let struck = Struck {
            at: at.block(),
            on_ground: self.bodies.get(&blow.target).is_some_and(|b| b.on_ground),
            resistance: self.equipment_of(blow.target).knockback_resistance,
        };
        if let Some(velocity) = velocity_of(blow, &struck, false, blow.push) {
            let command = CombatCommand::Velocity(velocity);
            self.send_command(blow.target, PlayerCommand::Combat(command));
        }
    }
}

fn slot_of(hand: Hand) -> EquipmentSlot {
    match hand {
        Hand::Main => EquipmentSlot::MainHand,
        Hand::Off => EquipmentSlot::OffHand,
    }
}
