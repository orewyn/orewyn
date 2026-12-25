//! What a mob holds and wears, and how likely it is to drop each piece.

use super::{Equip, ItemStack, ItemTable};
use crate::model::EquipmentSlot;

/// The chance of a mob to drop a piece that it spawned with, as vanilla's.
pub const DROP_CHANCE: f32 = 0.085;
/// The chance of a piece that a mob picked up: above 1, it drops whole and unharmed.
pub const KEPT_CHANCE: f32 = 2.0;

/// The slots that a mob has, in the order of [`Gear::items`]: main hand, off hand, feet, legs,
/// chest, head.
pub const GEAR_SLOTS: [EquipmentSlot; 6] = [
    EquipmentSlot::MainHand,
    EquipmentSlot::OffHand,
    EquipmentSlot::Feet,
    EquipmentSlot::Legs,
    EquipmentSlot::Chest,
    EquipmentSlot::Head,
];

/// The equipment of one mob.
#[derive(Debug, Clone, PartialEq)]
pub struct Gear {
    /// What is in each of [`GEAR_SLOTS`].
    pub items: [Option<ItemStack>; 6],
    /// The chance to drop each on death.
    pub chances: [f32; 6],
    /// Whether it takes better gear from the ground, as vanilla's `CanPickUpLoot`.
    pub picks_up: bool,
}

impl Default for Gear {
    fn default() -> Self {
        Self {
            items: Default::default(),
            chances: [DROP_CHANCE; 6],
            picks_up: false,
        }
    }
}

impl Gear {
    /// What is in `slot`.
    #[must_use]
    pub fn get(&self, slot: EquipmentSlot) -> Option<&ItemStack> {
        self.items[index_of(slot)].as_ref()
    }
}

/// Reads and writes the gear of a mob in its NBT.
pub trait GearFormat {
    /// The equipment of the mob whose network NBT `nbt` is, as vanilla's `equipment`,
    /// `drop_chances` and `CanPickUpLoot`. `None` when it says nothing of them, or names
    /// an item that the table does not have, which then stays as it is.
    fn gear(&self, table: &ItemTable, nbt: &[u8]) -> Option<Gear>;

    /// `nbt`, empty for none, with the equipment of `gear` written into it. Empty when
    /// there is nothing to write into an empty one.
    fn with_gear(&self, nbt: &[u8], gear: &Gear) -> Vec<u8>;
}

/// Where `slot` is in [`GEAR_SLOTS`].
#[must_use]
pub const fn index_of(slot: EquipmentSlot) -> usize {
    match slot {
        EquipmentSlot::MainHand => 0,
        EquipmentSlot::OffHand => 1,
        EquipmentSlot::Feet => 2,
        EquipmentSlot::Legs => 3,
        EquipmentSlot::Chest => 4,
        EquipmentSlot::Head => 5,
    }
}

/// The slot that an item goes to when a mob takes it: where it is worn, or the main hand.
#[must_use]
pub fn slot_for(equip: Option<Equip>) -> EquipmentSlot {
    equip.map_or(EquipmentSlot::MainHand, EquipmentSlot::from)
}
