//! Lighting a creeper with flint and steel or a fire charge, as `Creeper.mobInteract` of
//! 26.4.1: it swells from then on and nothing calms it.

use super::native::IGNITED;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::{GameMode, Hand, MetadataValue, SoundCategory};

impl State {
    /// Returns whether the item in the hand lit the fuse of `target`.
    pub(super) fn light_creeper(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let Some((slot, item)) = used.held.filter(|_| used.kind == "creeper") else {
            return false;
        };
        let (sound, burns) = match item.as_str() {
            "minecraft:flint_and_steel" => ("item.flintandsteel.use", false),
            "minecraft:fire_charge" => ("item.firecharge.use", true),
            _ => return false,
        };
        let Some(e) = self.entities.all.get_mut(&target) else {
            return false;
        };
        let at = e.position;
        e.describe(vec![(IGNITED, MetadataValue::Bool(true))]);
        let hostile = SoundCategory::Hostile;
        self.sound_near(&used.world, at, sound, hostile, (1.0, 1.0));
        if self.mode_of(player) != GameMode::Creative {
            if burns {
                let _ = self.inventory(player).take_one(slot);
            } else {
                self.wear_slot(player, slot, 1);
            }
            self.show_window(player);
        }
        self.swing(player, hand);
        true
    }
}
