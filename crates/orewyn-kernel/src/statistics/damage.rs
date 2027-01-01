//! What is told of damage and falls, by the rules of vanilla's `Player`.

use super::facts::Fact;
use crate::kernel::combat::{Outcome, PendingHit};
use crate::kernel::melee::Blow;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;

impl State {
    /// A blow that landed; `lost` is the health that it took.
    pub(crate) fn tell_damage(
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
    }

    /// A landing after falling `distance` blocks, as the block landed on counts it.
    pub(crate) fn tell_fall(&mut self, player: EntityId, distance: f64) {
        if distance > 0.0 {
            self.tell_fact(player, Fact::Fell(distance));
        }
    }
}
