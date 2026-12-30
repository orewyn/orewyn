//! Shears in the hand take off what a mob wears, if the `equippable` component of the item
//! says so (`can_be_sheared`), as in vanilla 26.4.1
//! ([ADR-3148](../../../../docs/adr/ADR-3148-shears-take-off-what-the-item-data-allows.md)).

use super::handwork::SHEARS;
use super::sizes::living_size;
use super::using::Used;
use crate::kernel::advancements::item;
use crate::kernel::entity_acts::SHEAR;
use crate::kernel::item_flow::Cause;
use crate::kernel::store::EntityId;
use crate::kernel::tick::State;
use crate::model::item::{DROP_CHANCE, ItemStack, index_of};
use crate::model::{Deed, EquipmentSlot, GameMode, Hand, SoundCategory};

/// The slots in the order that vanilla looks through them.
const SLOTS: [EquipmentSlot; 8] = [
    EquipmentSlot::MainHand,
    EquipmentSlot::OffHand,
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
    EquipmentSlot::Body,
    EquipmentSlot::Saddle,
];

/// One thing that shears are about to take off a mob.
pub(super) struct Worn {
    pub(super) slot: EquipmentSlot,
    pub(super) stack: ItemStack,
    /// Its sound, without `minecraft:`. Empty for none.
    pub(super) sound: String,
}

impl State {
    /// Takes the first thing off `target` that shears take off, with the shears in the hand.
    /// Returns whether there is one.
    pub(super) fn shear_gear(
        &mut self,
        player: EntityId,
        target: EntityId,
        hand: Hand,
        queued: Option<u8>,
    ) -> bool {
        let Some(used) = self.used_on_mob(player, target, hand, queued) else {
            return false;
        };
        let Some(worn) = self.shearable_gear(player, target, &used) else {
            return false;
        };
        self.shear_off((player, target), hand, &used, &worn)
    }

    /// What the shears of `used` would take off the mob. Armour that the rules of its type
    /// name is theirs to take off (`pet_armor`).
    fn shearable_gear(&mut self, player: EntityId, target: EntityId, used: &Used) -> Option<Worn> {
        let shears = used.held.as_ref().is_some_and(|(_, item)| item == SHEARS);
        let ridden = !self.entities.riding.riders(target).is_empty();
        let trades = matches!(used.kind, "villager" | "wandering_trader");
        if !shears || ridden || trades || self.body(player).stance.sneaking {
            return None;
        }
        let uuid = self.uuid_of(player).map(uuid::Uuid::into_bytes);
        let e = self.entities.all.get(&target)?;
        // Only its owner undresses a wolf.
        if used.kind == "wolf" && e.tame.map(|t| t.owner) != uuid {
            return None;
        }
        let gear = e.gear.as_deref()?;
        let armor = self.mob_rules(&used.world, used.kind).armor;
        let creative = self.mode_of(player) == GameMode::Creative;
        SLOTS.into_iter().find_map(|slot| {
            let stack = gear.get(slot)?;
            let (at, sound) = stack.kind.sheared.as_ref()?;
            let ruled = slot == EquipmentSlot::Body
                && armor
                    .as_ref()
                    .is_some_and(|a| a.items.iter().any(|i| *i == stack.kind.name));
            let free = creative || !self.binds(stack);
            (*at == slot && !ruled && free).then(|| Worn {
                slot,
                stack: stack.clone(),
                sound: sound.clone(),
            })
        })
    }

    /// Asks the plugins as for every use of shears on a mob, then empties the slot, drops
    /// what comes off and wears the shears.
    pub(super) fn shear_off(
        &mut self,
        (player, target): (EntityId, EntityId),
        hand: Hand,
        used: &Used,
        worn: &Worn,
    ) -> bool {
        let Some((slot, _)) = used.held else {
            return false;
        };
        let drops = vec![worn.stack.clone()];
        let asked = self.ask_plugins(SHEAR, |st| {
            st.asking_shear(player, target, slot, drops.clone())
        });
        let Some(decided) = asked else {
            return true;
        };
        let Some(e) = self.entities.all.get(&target) else {
            return true;
        };
        let [x, y, z] = e.position;
        let up = living_size(used.kind).map_or(0.0, |s| f64::from(s.1));
        self.set_gear(target, worn.slot, None);
        // The next item of the slot drops by the usual chance again.
        if let Some(gear) = self
            .entities
            .all
            .get_mut(&target)
            .and_then(|e| e.gear.as_mut())
        {
            gear.chances[index_of(worn.slot)] = DROP_CHANCE;
        }
        if !worn.sound.is_empty() {
            let by = SoundCategory::Neutral;
            self.sound_near(&used.world, [x, y, z], &worn.sound, by, (1.0, 1.0));
        }
        for stack in decided.drops.unwrap_or(drops) {
            self.making(Cause::Loot, |st| {
                st.drop_from_entity(&used.world, [x, y + up, z], stack);
            });
        }
        self.show_mount_viewers(target);
        self.wear_used(player, slot, 1);
        self.swing(player, hand);
        let kind = format!("minecraft:{}", used.kind);
        self.deed(player, || Deed::ShearedEquipment(item(&worn.stack), kind));
        true
    }
}
