//! The stab of a spear: it hits every player along the look, as vanilla's
//! `PiercingWeapon`, and Lunge throws the attacker forward.
//!
//! `ponytail:` no charge while the spear is held up (its `kinetic_weapon`); upgrade
//! path: the speed of both, which the instance does not follow yet.

use super::blow::{Blow, Push};
use crate::kernel::combat::{self, AttackState, Cause, Source, cos, sin};
use crate::kernel::hunger::Exertion;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{CombatCommand, EquipmentSlot, GameMode, PlayerCommand, SoundCategory};

/// The nearest and the farthest that a stab hits, then those of a creative player.
const REACH: (f64, f64) = (2.0, 4.5);
const CREATIVE_REACH: (f64, f64) = (2.0, 6.5);
const MARGIN: f64 = 0.125;
/// The ticks that a stab may come early, for the way of the packet.
const EARLY: u64 = 5;
/// The food points under which nobody lunges.
const HUNGRY: u32 = 7;
const RADIANS: f32 = 0.017_453_292;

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
        let Some((at, _, eye)) = self.box_of(attacker) else {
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
        let (yaw, pitch) = (f64::from(at.yaw * RADIANS), f64::from(at.pitch * RADIANS));
        let look = [-sin(yaw) * cos(pitch), -sin(pitch), cos(yaw) * cos(pitch)].map(f64::from);
        let from = [at.x, at.y + eye, at.z];
        let Some(kind) = data.kind("spear") else {
            return;
        };
        let wielded = self.wielded(attacker, Some(&spear));
        for target in self.along(attacker, from, look, mode) {
            let living = self.fighter(target).living.clone();
            let Some(swing) = combat::swing(&data, &state, &living) else {
                continue;
            };
            let source = Source {
                armor_effectiveness: swing.armor_effectiveness,
                ..Source::melee(kind, Cause::Player, at.block())
            };
            let push = (swing.knockback > 0.0).then_some(Push {
                power: f64::from(swing.knockback),
                yaw: at.yaw,
            });
            self.strike(Blow {
                attacker: Some(attacker),
                push,
                exhausts: true,
                weapon: wielded.clone(),
                ..Blow::new(target, source, swing.damage)
            });
        }
        self.fighter(attacker).reset = Some(tick);
        if let Some(world) = self.members.get(&attacker).cloned() {
            let wooden = if spear.ends_with("wooden_spear") {
                "item.spear_wood.attack"
            } else {
                "item.spear.attack"
            };
            self.sound_near(
                &world,
                at.block(),
                wooden,
                SoundCategory::Player,
                (1.0, 1.0),
            );
        }
        self.lunge(attacker, look, mode);
    }

    /// The players whom a stab from the eyes at `from` along `look` meets.
    fn along(
        &mut self,
        attacker: EntityId,
        from: [f64; 3],
        look: [f64; 3],
        mode: GameMode,
    ) -> Vec<EntityId> {
        let (near, far) = if mode == GameMode::Creative {
            CREATIVE_REACH
        } else {
            REACH
        };
        let to: [f64; 3] = std::array::from_fn(|a| from[a] + look[a] * far);
        let mut met = Vec::new();
        let players: Vec<EntityId> = self.players.values().copied().collect();
        for target in players {
            let Some((_, body, _)) = self.box_of(target) else {
                continue;
            };
            let [low, high] = [body.min, body.max].map(<[f64; 3]>::from);
            let closest: f64 = (0..3)
                .map(|a| (from[a] - from[a].clamp(low[a], high[a])).powi(2))
                .sum();
            let on_way = body
                .shrunk(-MARGIN)
                .entered(from.into(), to.into(), 1.0)
                .is_some();
            if closest >= near * near && on_way && self.may_hurt(attacker, target) {
                met.push(target);
            }
        }
        met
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
