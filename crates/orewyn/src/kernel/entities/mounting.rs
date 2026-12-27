//! A player saddles a mount of the provider, or gets on it
//! ([ADR-0736](../../../../../docs/adr/ADR-0736-the-provider-of-mobs-says-how-they-are-ridden.md)).

use super::dispensed::{rules, worn_slot};
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, KEPT_CHANCE, index_of, slot_for};
use crate::model::{EquipmentSlot, GameMode, Hand, SoundCategory};

impl State {
    /// Returns whether the use saddled `target` or put the player on it.
    pub(super) fn ride_mob(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(mount) = self.mount_of(target) else {
            return false;
        };
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let held = used.held.as_ref().map(|(_, item)| item.as_str());
        if !self.is_saddled(target, &mount) {
            let saddle = mount.saddle.as_deref().unwrap_or_default();
            let Some(e) = self.entities.all.get(&target) else {
                return false;
            };
            let free = held == Some(saddle)
                && (!mount.breaks_in || e.tame.is_some())
                && e.gear
                    .as_deref()
                    .and_then(|g| g.get(worn_slot(saddle)))
                    .is_none();
            if free && let Some((from, item)) = &used.held {
                self.saddle(player, target, *from, item);
                return true;
            }
            // A mount that is tamed by riding is got on without one.
            if !mount.breaks_in {
                return false;
            }
        }
        let empty_or_reins = held.is_none_or(|h| mount.steer.as_deref() == Some(h));
        let may = empty_or_reins && !self.body(player).stance.sneaking;
        let hull = self.hull_of(target).filter(|_| may);
        hull.is_some_and(|hull| self.sit_on(player, target, hull, usize::from(mount.seats)))
    }

    /// Puts the item in the inventory slot `from` of the player on `mob`, which keeps it and
    /// stays.
    fn saddle(&mut self, player: EntityId, mob: EntityId, from: usize, item: &str) {
        let Some(stack) = self.inventory(player).own.get(from).cloned().flatten() else {
            return;
        };
        let slot = rules::slot(item).unwrap_or_else(|| slot_for(stack.kind.equip));
        let one = ItemStack { count: 1, ..stack };
        let sound = one.kind.equip_sound.clone();
        self.set_gear(mob, slot, Some(one));
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, from, item);
        }
        let Some(e) = self.entities.all.get_mut(&mob) else {
            return;
        };
        e.gear.get_or_insert_default().chances[index_of(slot)] = KEPT_CHANCE;
        e.natural = None;
        let (world, at) = (e.world().clone(), e.position);
        let kind = e.kind.info().map_or("", |k| k.name);
        let own = (slot == EquipmentSlot::Saddle).then(|| rules::saddle_sound(kind));
        if let Some(sound) = own.or(sound.as_deref()) {
            self.sound_near(&world, at, sound, SoundCategory::Neutral, (1.0, 1.0));
        }
    }
}
