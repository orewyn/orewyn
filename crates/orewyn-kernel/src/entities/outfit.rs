//! What a player or a dispenser puts on a mount of the provider, and the chest that it carries
//! ([ADR-0754](../../../../docs/adr/ADR-0754-the-provider-of-mobs-says-what-a-mount-wears.md)).
//! The core holds no list of mobs or items for it: the [`Mount`](orewyn_shared::world::mobs::Mount)
//! of a type says both.

use super::dispensed::{rules, worn_slot};
use crate::kernel::inventory::Holding;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{ItemStack, KEPT_CHANCE, index_of};
use crate::model::{EquipmentSlot, GameMode, MetadataValue, SoundCategory};

/// The item that gives a mount its chest, and that the mount drops with what the chest holds.
pub(crate) const CHEST_ITEM: &str = "minecraft:chest";

/// The metadata index of a donkey, mule or llama that says it carries a chest.
const CARRIES_CHEST: u8 = 19;

impl State {
    /// The slot that the mount `mob` wears `item` in, if it takes it. A wild one that is
    /// tamed by riding takes nothing.
    pub(crate) fn mount_slot(&self, mob: EntityId, item: &str) -> Option<EquipmentSlot> {
        let mount = self.mount_of(mob)?;
        if self.breaks_in_wild(mob) {
            return None;
        }
        if mount.saddle.as_deref() == Some(item) {
            return Some(worn_slot(item));
        }
        (mount.wears.iter().any(|w| w == item)).then_some(EquipmentSlot::Body)
    }

    /// The columns of 3 slots of the chest that `mob` can carry; 0 for one that takes none.
    pub(crate) fn chest_columns(&self, mob: EntityId) -> u8 {
        let takes = |m: &orewyn_shared::world::mobs::Mount| m.chest > 0;
        let Some(mount) = self.mount_of(mob).filter(takes) else {
            return 0;
        };
        if self.breaks_in_wild(mob) {
            return 0;
        }
        let e = self.entities.all.get(&mob);
        let own = e.and_then(|e| e.attributes).map_or(0, |a| a.strength);
        if own > 0 { own } else { mount.chest }
    }

    /// Whether `mob` carries a chest.
    pub(crate) fn has_chest(&self, mob: EntityId) -> bool {
        let format = self.player_settings.items.format.as_ref();
        let kept = self.entities.all.get(&mob).and_then(|e| e.kept.as_deref());
        format.zip(kept).is_some_and(|(f, k)| f.mount(&k.nbt).chest)
    }

    /// Puts a chest on `mob`, which shows it, keeps it and stays. Returns whether it could.
    pub(crate) fn add_chest(&mut self, mob: EntityId) -> bool {
        let Some(format) = self.player_settings.items.format.clone() else {
            return false;
        };
        let Some(e) = self.entities.all.get_mut(&mob) else {
            return false;
        };
        let Some(kind) = e.kind.info().map(|k| k.name) else {
            return false;
        };
        let kept = e.kept.get_or_insert_default();
        kept.nbt = format.with_chest(&kept.nbt, true);
        let looks = format.appearance(kind, &kept.nbt);
        e.describe(looks);
        e.natural = None;
        let (world, at) = (e.world().clone(), e.position);
        let sound = rules::chest_sound(kind);
        self.sound_near(&world, at, sound, SoundCategory::Block, (1.0, 1.0));
        true
    }

    /// Takes the chest of `mob` away with what it holds.
    pub(crate) fn remove_chest(&mut self, mob: EntityId) {
        let Some(format) = self.player_settings.items.format.clone() else {
            return;
        };
        self.set_chest_items(mob, &[]);
        let Some(e) = self.entities.all.get_mut(&mob) else {
            return;
        };
        let kept = e.kept.get_or_insert_default();
        kept.nbt = format.with_chest(&kept.nbt, false);
        e.describe(vec![(CARRIES_CHEST, MetadataValue::Bool(false))]);
    }

    /// Puts `one` into `slot` of `mob`, which keeps it and stays.
    pub(crate) fn put_on(&mut self, mob: EntityId, slot: EquipmentSlot, one: ItemStack) {
        let equip_sound = one.kind.equip_sound.clone();
        self.set_gear(mob, slot, Some(one));
        let Some(e) = self.entities.all.get_mut(&mob) else {
            return;
        };
        // A chance over 1: it drops whole when the mob dies.
        e.gear.get_or_insert_default().chances[index_of(slot)] = KEPT_CHANCE;
        e.natural = None;
        let (world, at) = (e.world().clone(), e.position);
        let kind = e.kind.info().map_or("", |k| k.name);
        let own = (slot == EquipmentSlot::Saddle).then(|| rules::saddle_sound(kind));
        if let Some(sound) = own.or(equip_sound.as_deref()) {
            self.sound_near(&world, at, sound, SoundCategory::Neutral, (1.0, 1.0));
        }
    }

    /// Takes what the hand in the inventory slot `from` of `player` holds onto the mount, as a
    /// chest or gear. Returns whether it did.
    pub(super) fn dress_by_hand(
        &mut self,
        player: EntityId,
        mob: EntityId,
        from: usize,
        item: &str,
    ) -> bool {
        if item == CHEST_ITEM && self.chest_columns(mob) > 0 && !self.has_chest(mob) {
            if !self.add_chest(mob) {
                return false;
            }
        } else {
            let Some(slot) = self.mount_slot(mob, item) else {
                return false;
            };
            let worn = self.entities.all.get(&mob).and_then(|e| e.gear.as_deref());
            if worn.is_some_and(|g| g.get(slot).is_some()) {
                return false;
            }
            let Some(stack) = self.inventory(player).own.get(from).cloned().flatten() else {
                return false;
            };
            self.put_on(mob, slot, ItemStack { count: 1, ..stack });
        }
        if self.mode_of(player) != GameMode::Creative {
            self.use_up(player, from, item);
        }
        self.show_mount_viewers(mob);
        true
    }

    /// Shows those who look into the mount what it wears and holds now.
    pub(crate) fn show_mount_viewers(&mut self, mob: EntityId) {
        let Some(world) = self.entities.all.get(&mob).map(|e| e.world().clone()) else {
            return;
        };
        self.show_vehicle_viewers(&world, Holding::Mount(mob), None);
    }

    /// What the chest of `mob` holds, by slot.
    pub(crate) fn chest_items(&self, mob: EntityId) -> Vec<(u8, ItemStack)> {
        let items = &self.player_settings.items;
        let kept = self.entities.all.get(&mob).and_then(|e| e.kept.as_deref());
        let found = items.format.as_ref().zip(kept);
        found.map_or_else(Vec::new, |(f, k)| f.chest_items(&items.table, &k.nbt))
    }

    /// Keeps `items` as what the chest of `mob` holds, which is saved with it.
    pub(crate) fn set_chest_items(&mut self, mob: EntityId, items: &[(u8, ItemStack)]) {
        let Some(format) = self.player_settings.items.format.clone() else {
            return;
        };
        if let Some(e) = self.entities.all.get_mut(&mob) {
            let kept = e.kept.get_or_insert_default();
            kept.nbt = format.with_chest_items(&kept.nbt, items);
        }
    }

    /// The chest of a mount that dies and what it holds.
    pub(super) fn chest_spoils(&self, mob: EntityId) -> Vec<ItemStack> {
        if !self.has_chest(mob) {
            return Vec::new();
        }
        let chest = self.player_settings.items.table.get(CHEST_ITEM);
        let chest = chest.and_then(|kind| ItemStack::new(kind, 1));
        let held = self.chest_items(mob).into_iter().map(|(_, stack)| stack);
        chest.into_iter().chain(held).collect()
    }
}
