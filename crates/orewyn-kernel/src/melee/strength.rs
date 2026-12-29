//! How hard a swing hits what has no health, such as a minecart.

use crate::kernel::combat;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{AttributeModifier, EquipmentSlot};

/// The attack speed of a bare hand, per second.
const HAND_SPEED: f32 = 4.0;

impl State {
    /// The attack damage of a swing of the player, which resets their cooldown. `queued` is
    /// the cooldown at the packet, when the action waited for the plugins.
    #[allow(clippy::cast_precision_loss, reason = "a few ticks")]
    pub(crate) fn blow_strength(&mut self, player: EntityId, queued: Option<u64>) -> f32 {
        self.sync_held(player);
        let held = self.item_in(player, EquipmentSlot::MainHand);
        let weapon = held.as_deref().and_then(combat::weapon);
        let (damage, speed) = weapon.map_or((0.0, 0.0), |w| (w.damage, w.speed));
        let cooldown = 20.0 / (HAND_SPEED + speed);
        let since = queued.or_else(|| self.since_reset(player));
        let charge = since.map_or(1.0, |t| ((t as f32 + 0.5) / cooldown).clamp(0.0, 1.0));
        let tick = self.tick;
        self.fighter(player).reset = Some(tick);
        let (base, _) = self.attack_damage(player);
        let full = base + f64::from(damage);
        let changed = self.player_changes(player);
        let full = changed.map_or(full, |c| c.modified("attack_damage", full));
        #[expect(clippy::cast_possible_truncation, reason = "0 to 2048")]
        let full = full as f32;
        full * (0.2 + charge * charge * 0.8)
    }

    /// The base of the `attack_damage` of a player, and what plugins added to it.
    pub(super) fn attack_damage(&self, player: EntityId) -> (f64, Vec<AttributeModifier>) {
        let changed = self.player_changes(player);
        let base = changed.map_or(1.0, |c| c.base("attack_damage", 1.0));
        let added = changed.map(|c| c.modifiers("attack_damage").to_vec());
        (base, added.unwrap_or_default())
    }
}
