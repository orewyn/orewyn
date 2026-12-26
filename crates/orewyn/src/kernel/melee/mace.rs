//! The smash of a mace that falls on its target, as vanilla's `MaceItem`.

use crate::kernel::combat::{CombatData, Enchantment};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{CombatCommand, EquipmentSlot, PlayerCommand, SoundCategory};

/// Blocks fallen over which a hit is a smash.
pub(super) const SMASH_FALL: f64 = 1.5;
/// How far around the target a smash throws others, and the speed up that it gives.
const SHOCK: f64 = 3.5;
const UP: f64 = 0.7;
/// The radius of a wind burst.
const BURST: f32 = 3.5;

/// The damage that a smash after `fallen` blocks adds.
pub(super) fn smash_bonus(data: &CombatData, on: &[Enchantment], fallen: f64) -> f32 {
    #[expect(clippy::cast_possible_truncation, reason = "vanilla counts in floats")]
    let fallen = fallen as f32;
    let fall = if fallen <= 3.0 {
        4.0 * fallen
    } else if fallen <= 8.0 {
        12.0 + 2.0 * (fallen - 3.0)
    } else {
        22.0 + (fallen - 8.0)
    };
    let per_block: f32 = on
        .iter()
        .map(|&e| data.enchantments.smash_per_block(e))
        .sum();
    fall + per_block * fallen
}

impl State {
    /// What a smash that hurt does beside: the attacker lands softly, those around the
    /// target are thrown, and Wind Burst lifts the attacker again.
    pub(in crate::kernel) fn after_smash(
        &mut self,
        attacker: EntityId,
        target: EntityId,
        (at, on_ground): ([f64; 3], bool),
    ) {
        let Some(data) = self.player_settings.combat.clone() else {
            return;
        };
        let height = self
            .activity
            .positions
            .get(&attacker)
            .map_or(at[1], |p| p.y);
        let fallen = self.fighter(attacker).peak.take();
        let fallen = fallen.map_or(0.0, |peak| (peak - height).max(0.0));
        self.exposure(attacker).fallen = 0.0;
        let still = CombatCommand::Velocity([0.0, 0.01, 0.0]);
        self.send_command(attacker, PlayerCommand::Combat(still));
        self.shock(attacker, target, at, fallen);

        let burst = self
            .enchantments_in(attacker, EquipmentSlot::MainHand)
            .into_iter()
            .find_map(|on| data.enchantments.wind_burst(on));
        let Some(world) = self.members.get(&attacker).cloned() else {
            return;
        };
        let sound = match (on_ground, fallen > 5.0) {
            (false, _) => "item.mace.smash_air",
            (true, false) => "item.mace.smash_ground",
            (true, true) => "item.mace.smash_ground_heavy",
        };
        self.sound_near(&world, at, sound, SoundCategory::Player, (1.0, 1.0));
        if let Some(multiplier) = burst
            && let Some(from) = self
                .activity
                .positions
                .get(&attacker)
                .map(|p| [p.x, p.y, p.z])
        {
            let by = Some(attacker);
            self.wind_burst(&world, from, BURST, multiplier, by, "minecraft:player");
        }
    }

    /// Throws the players near the target away from it.
    fn shock(&mut self, attacker: EntityId, target: EntityId, at: [f64; 3], fallen: f64) {
        let near: Vec<EntityId> = self.players.values().copied().collect();
        for other in near {
            if other == target || !self.may_hurt(attacker, other) {
                continue;
            }
            let Some(there) = self.activity.positions.get(&other).map(|p| [p.x, p.y, p.z]) else {
                continue;
            };
            let [x, y, z]: [f64; 3] = std::array::from_fn(|a| there[a] - at[a]);
            let distance = (x * x + y * y + z * z).sqrt();
            let flat = x.hypot(z);
            if distance > SHOCK || flat == 0.0 {
                continue;
            }
            let heavy = if fallen > 5.0 { 2.0 } else { 1.0 };
            let resistance = self.equipment_of(other).knockback_resistance;
            let power = (SHOCK - distance) * UP * heavy * (1.0 - resistance);
            if power > 0.0 {
                let push = [x / flat * power, UP, z / flat * power];
                let push = CombatCommand::Impulse(push);
                self.send_command(other, PlayerCommand::Combat(push));
            }
        }
    }
}
