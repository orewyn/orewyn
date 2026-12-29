//! Which family module an entity type uses.

use crate::wire::NbtCompound;

use super::fields::Fields;
use super::{
    ArmorStand, BlockDisplay, Cushion, EndCrystal, ExperienceOrb, FallingBlock, Interaction, Item,
    ItemDisplay, ItemFrame, LeashKnot, Painting, TextDisplay,
};

/// Declares [`Family`] with one variant and module for each family.
macro_rules! families {
    ($($(#[$doc:meta])* $variant:ident($ty:ty): $($id:literal)|+,)*) => {
        /// The typed fields of a family of entity types.
        #[derive(Debug, Clone, Default, PartialEq)]
        #[non_exhaustive]
        pub enum Family {
            /// A type without its own module: all its fields are in `extra`.
            #[default]
            Other,
            $($(#[$doc])* $variant(Box<$ty>),)*
        }

        impl Family {
            /// Reads the fields of the type `id`; a missing namespace means `minecraft`.
            pub(super) fn read(id: Option<&str>, fields: &mut Fields<'_>) -> Self {
                match id.map(|id| id.strip_prefix("minecraft:").unwrap_or(id)) {
                    $(Some($($id)|+) => Self::$variant(Box::new(<$ty>::read(fields))),)*
                    _ => Self::Other,
                }
            }

            pub(super) fn write(&self, out: &mut NbtCompound) {
                match self {
                    Self::Other => {}
                    $(Self::$variant(family) => family.write(out),)*
                }
            }
        }
    };
}

families! {
    /// A dropped item.
    Item(Item): "item",
    /// An experience orb.
    ExperienceOrb(ExperienceOrb): "experience_orb",
    /// A block display.
    BlockDisplay(BlockDisplay): "block_display",
    /// An item display.
    ItemDisplay(ItemDisplay): "item_display",
    /// A text display.
    TextDisplay(TextDisplay): "text_display",
    /// An interaction entity.
    Interaction(Interaction): "interaction",
    /// An armour stand.
    ArmorStand(ArmorStand): "armor_stand",
    /// An item frame.
    ItemFrame(ItemFrame): "item_frame" | "glow_item_frame",
    /// A painting.
    Painting(Painting): "painting",
    /// A cushion.
    Cushion(Cushion): "cushion",
    /// An end crystal.
    EndCrystal(EndCrystal): "end_crystal",
    /// A leash knot.
    LeashKnot(LeashKnot): "leash_knot",
    /// A falling block.
    FallingBlock(FallingBlock): "falling_block",
}
