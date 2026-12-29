//! The damage and fall counters, by the rules of vanilla's `Player`.

use super::facts::Fact;
use crate::kernel::combat::{Outcome, PendingHit};
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

/// Vanilla does not count a fall shorter than this.
const SHORTEST_FALL: f64 = 2.0;

/// Health points in the tenths that vanilla counts.
#[expect(clippy::cast_possible_truncation, reason = "a damage; saturates")]
fn tenths(damage: f32) -> i32 {
    // Vanilla leaves out the damage of `/kill`, which is the largest float.
    if damage < f32::MAX {
        (damage * 10.0).round() as i32
    } else {
        0
    }
}

impl State {
    fn count_points(&mut self, player: EntityId, key: &str, damage: f32) {
        let amount = tenths(damage);
        if amount > 0 {
            self.custom(player, key, amount);
        }
    }

    /// A blow that landed; `lost` is the health that it took.
    pub(crate) fn count_damage(
        &mut self,
        blow: &Blow,
        hit: &PendingHit,
        outcome: &Outcome,
        lost: f32,
    ) {
        let resolved = outcome.resolved;
        let resisted = resolved.after_armor - resolved.after_resistance;
        let blocked = hit.shield.map_or(0.0, |shield| shield.blocked);
        let target = blow.target;
        let points = [blocked, resisted, resolved.absorbed, resolved.health];
        if points.iter().any(|&p| p > 0.0 && p < f32::MAX) {
            self.tell_fact(target, Fact::Hurt(points));
        }
        if let Some(attacker) = blow.attacker.filter(|_| lost > 0.0 && lost < f32::MAX) {
            self.tell_fact(attacker, Fact::Hit(lost, blow.exhausts));
        }
        self.count_points(target, "minecraft:damage_blocked_by_shield", blocked);
        self.count_points(target, "minecraft:damage_resisted", resisted);
        self.count_points(target, "minecraft:damage_absorbed", resolved.absorbed);
        self.count_points(target, "minecraft:damage_taken", resolved.health);
        // As vanilla: the target of a swing or a stab, not of a sweep or a shot.
        if let Some(attacker) = blow.attacker.filter(|_| blow.exhausts) {
            self.count_points(attacker, "minecraft:damage_dealt", lost);
        }
    }

    /// A landing after falling `distance` blocks, as the block landed on counts it.
    #[expect(clippy::cast_possible_truncation, reason = "a distance; saturates")]
    pub(crate) fn count_fall(&mut self, player: EntityId, distance: f64) {
        if distance > 0.0 {
            self.tell_fact(player, Fact::Fell(distance));
        }
        if distance >= SHORTEST_FALL {
            let centimetres = (distance * 100.0).round() as i32;
            self.custom(player, "minecraft:fall_one_cm", centimetres);
        }
    }
}
