//! A spear, as vanilla's `PiercingWeapon` and `KineticWeapon`: a stab hits everything along
//! the look, a spear that is held up hits by the speed of both, and Lunge throws the attacker
//! forward.
//!
//! `ponytail:` it meets players and mobs only, not boats, minecarts, end crystals or placed
//! entities; upgrade path: hand them to what a swing at them does. A spear's numbers are those
//! of its item, not of a stack that changes its components.

use super::blow::{Blow, Push};
use crate::kernel::combat::{self, AttackState, Cause, Source};
use crate::kernel::hunger::Exertion;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{CombatCommand, EquipmentSlot, GameMode, PlayerCommand, SoundCategory};

mod along;
mod charge;
mod motion;
mod pierce;

/// What combat keeps about one player for its spear.
#[derive(Debug, Default)]
pub(super) struct Held {
    /// The way of the last move, and its tick.
    motion: ([f64; 3], u64),
    /// The spear that is held up.
    charge: Option<charge::Charge>,
}

/// The ticks that a stab may come early, for the way of the packet.
const EARLY: u64 = 5;
/// The food points under which nobody lunges.
const HUNGRY: u32 = 7;

impl State {
    /// The stab key: needs a spear and a full cooldown.
    pub(crate) fn stab(&mut self, attacker: EntityId) {
        let held = self.item_in(attacker, EquipmentSlot::MainHand);
        let spear = held.filter(|name| name.ends_with("_spear"));
        let (Some(spear), Some(data)) = (spear, self.player_settings.combat.clone()) else {
            return;
        };
        let weapon = combat::weapon(&spear);
        let mode = self.mode_of(attacker);
        let Some((at, ..)) = self.box_of(attacker) else {
            return;
        };
        let enchantments = self.enchantments_in(attacker, EquipmentSlot::MainHand);
        let living = self.fighter(attacker).living.clone();
        let tick = self.tick;
        let since = self.since_reset(attacker);
        let ticks = since.map_or(u32::MAX, |t| u32::try_from(t + EARLY).unwrap_or(u32::MAX));
        let (base_damage, changes) = self.attack_damage(attacker);
        let state = AttackState {
            attacker: &living,
            base_damage,
            changes: &changes,
            base_knockback: 0.0,
            weapon: weapon.as_ref(),
            enchantments: &enchantments,
            ticks_since_reset: ticks,
            sprinting: false,
            on_ground: false,
            fall_distance: 0.0,
            climbing: false,
            in_water: false,
            riding: false,
            horizontal_speed_sq: 0.0,
            movement_speed: 0.1,
        };
        if mode == GameMode::Spectator || self.deaths.is_dead(attacker) || state.strength() < 1.0 {
            return;
        }
        let Some(kind) = data.kind("spear") else {
            return;
        };
        let wielded = self.wielded(attacker, Some(&spear));
        let look = along::look(at);
        let way = self.way_of(attacker, &motion::Seen::new());
        let mut hit = false;
        for target in self.along(attacker, look, way) {
            let Some(victim) = self.victim(target) else {
                continue;
            };
            let Some(swing) = combat::swing(&data, &state, &victim) else {
                continue;
            };
            let source = Source {
                armor_effectiveness: swing.armor_effectiveness,
                ..Source::melee(kind, Cause::Player, at.block())
            };
            let push = Some(Push {
                power: f64::from(swing.knockback),
                yaw: at.yaw,
                thrust: true,
            });
            let blow = Blow {
                attacker: Some(attacker),
                push,
                exhausts: true,
                weapon: wielded.clone(),
                ..Blow::new(target, source, swing.damage)
            };
            if !self.strike_if_hurts(blow.clone()) {
                self.shove(attacker, &blow);
            }
            hit = true;
        }
        self.fighter(attacker).reset = Some(tick);
        if hit {
            self.spear_sound(attacker, &spear, "hit");
        }
        self.spear_sound(attacker, &spear, "attack");
        self.lunge(attacker, look, mode);
    }

    /// A sound of the spear `spear` where its holder is.
    fn spear_sound(&mut self, holder: EntityId, spear: &str, what: &str) {
        let at = self.activity.positions.get(&holder).copied();
        let (Some(at), Some(world)) = (at, self.members.get(&holder).cloned()) else {
            return;
        };
        let wood = if spear.ends_with("wooden_spear") {
            "_wood"
        } else {
            ""
        };
        let name = format!("item.spear{wood}.{what}");
        let category = SoundCategory::Player;
        self.sound_near(&world, at.block(), &name, category, (1.0, 1.0));
    }

    /// Lunge: forward, for food and a point of the spear's wear.
    fn lunge(&mut self, attacker: EntityId, [x, _, z]: [f64; 3], mode: GameMode) {
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let lunge = self
            .enchantments_in(attacker, EquipmentSlot::MainHand)
            .into_iter()
            .find_map(|on| data.enchantments.lunge(on));
        let Some((exhaustion, speed)) = lunge else {
            return;
        };
        let fed = mode == GameMode::Creative || self.fighter(attacker).hunger.food.food >= HUNGRY;
        let gliding = self.bodies.get(&attacker).is_some_and(|b| b.stance.gliding);
        if !fed || gliding || self.body_in_water(attacker) {
            return;
        }
        self.exhaust(attacker, Exertion::Lunge, exhaustion);
        let push = CombatCommand::Impulse([x * speed, 0.0, z * speed]);
        self.send_command(attacker, PlayerCommand::Combat(push));
        let selected = self.inventory(attacker).selected;
        if mode != GameMode::Creative {
            self.wear_held(attacker, selected, 1);
            self.show_window(attacker);
        }
    }
}
