//! The places where a mob, an NPC or an armour stand holds or wears an item.

/// A place where a mob, an NPC or an armour stand holds or wears an item.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum EquipmentSlot {
    /// The hand it holds things in.
    MainHand,
    /// The other hand.
    OffHand,
    /// Boots.
    Feet,
    /// Leggings.
    Legs,
    /// A chestplate or an elytra.
    Chest,
    /// A helmet or any block or item worn on the head.
    Head,
    /// The armour or cloth of an animal, such as a harness. Only a mob has it.
    Body,
    /// The saddle. Only a mob has it.
    Saddle,
}
