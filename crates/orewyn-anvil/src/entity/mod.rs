//! Entity NBT, as in the `entities/` region files and in structures.
//!
//! Each family of entities is one small module of typed fields. A field is
//! typed only when it has the NBT type vanilla writes; everything else, unknown
//! entities included, stays in [`Entity::extra`] and is written back as it was.
//! A later milestone adds a family with a new module and one line in
//! [`family`](Family).

#[macro_use]
mod fields;

mod armor_stand;
mod base;
mod block_display;
mod chunk;
mod cushion;
mod display;
mod end_crystal;
mod experience_orb;
mod falling_block;
mod family;
mod interaction;
mod item;
mod item_display;
mod item_frame;
mod leash_knot;
mod painting;
#[cfg(test)]
mod tests;
mod text_display;

use crate::wire::NbtCompound;

pub use armor_stand::ArmorStand;
pub use base::Base;
pub use block_display::BlockDisplay;
pub use chunk::EntityChunk;
pub use cushion::Cushion;
pub use display::Display;
pub use end_crystal::EndCrystal;
pub use experience_orb::ExperienceOrb;
pub use falling_block::FallingBlock;
pub use family::Family;
use fields::Fields;
pub use interaction::Interaction;
pub use item::Item;
pub use item_display::ItemDisplay;
pub use item_frame::ItemFrame;
pub use leash_knot::LeashKnot;
pub use painting::Painting;
pub use text_display::{TextDisplay, TextFields};

/// One entity with its riders.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Entity {
    /// The type, such as `minecraft:item`.
    pub id: Option<String>,
    /// The fields every entity has.
    pub base: Base,
    /// The fields of its family.
    pub family: Family,
    /// The entities riding this one.
    pub passengers: Vec<Entity>,
    /// Every field that is not typed above, kept unchanged.
    pub extra: NbtCompound,
}

impl Entity {
    /// Reads an entity. Nothing is lost: what is not understood goes to [`Entity::extra`].
    #[must_use]
    pub fn decode(nbt: &NbtCompound) -> Self {
        let mut fields = Fields::new(nbt);
        let id: Option<String> = fields.take("id");
        let base = Base::read(&mut fields);
        let family = Family::read(id.as_deref(), &mut fields);
        let passengers = fields.take("Passengers").unwrap_or_default();
        Self {
            id,
            base,
            family,
            passengers,
            extra: fields.rest(),
        }
    }

    /// Writes the entity. A typed field that is set replaces the same name in `extra`.
    #[must_use]
    pub fn encode(&self) -> NbtCompound {
        let mut out = self.extra.clone();
        fields::put(&mut out, "id", self.id.as_ref());
        self.base.write(&mut out);
        self.family.write(&mut out);
        if !self.passengers.is_empty() {
            fields::put(&mut out, "Passengers", Some(&self.passengers));
        }
        out
    }
}
