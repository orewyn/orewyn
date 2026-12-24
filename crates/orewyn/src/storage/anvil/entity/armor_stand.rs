//! Armour stands.

use crate::protocol::NbtCompound;

nbt_fields! {
    /// An armour stand. Its living entity fields, health and attributes among
    /// them, stay in [`Entity::extra`](super::Entity::extra) until milestone 0.3.1.
    ArmorStand {
        /// What it holds and wears, by slot.
        equipment: NbtCompound = "equipment",
        /// Whether it is invisible.
        invisible: bool = "Invisible",
        /// Whether it is small.
        small: bool = "Small",
        /// Whether it has arms.
        show_arms: bool = "ShowArms",
        /// The slots players cannot change, as bits.
        disabled_slots: i32 = "DisabledSlots",
        /// Whether it has no base plate.
        no_base_plate: bool = "NoBasePlate",
        /// Whether it is a marker without a hit box.
        marker: bool = "Marker",
        /// The rotations of its parts.
        pose: NbtCompound = "Pose",
    }
}
