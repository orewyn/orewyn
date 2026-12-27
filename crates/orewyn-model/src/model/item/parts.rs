//! What a `ContainerFormat` reads of an item and is told of a placed block.

use std::sync::Arc;

use crate::model::EffectInstance;

/// A block entity that an item has just placed, for [`ContainerFormat::filled_by_item`].
#[derive(Debug, Clone, Copy)]
pub struct PlacedBlock<'a> {
    /// Its type, such as `minecraft:chest`.
    pub block_entity: &'a str,
    /// How many item slots it has; 0 for none.
    pub slots: u8,
    /// Whether the player may apply the item's `block_entity_data` to this type.
    pub data: bool,
}

/// What a crossbow holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoadedProjectile {
    /// The item, such as `minecraft:arrow`.
    pub name: String,
    /// Only a creative player picks it up.
    pub intangible: bool,
    /// How many copies of it are loaded with it, as by Multishot; nobody picks them up.
    pub extra: u8,
    /// Its own components, such as the stars of a firework rocket.
    pub components: Arc<[u8]>,
}

/// The changed `instrument` component of one item.
#[derive(Debug, Clone, PartialEq)]
pub enum InstrumentRef {
    /// An entry of the registry, such as `minecraft:sing_goat_horn`.
    Named(String),
    /// One that the item holds itself.
    Inline(super::Instrument),
}

/// The changed potion components of one item.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PotionContents {
    /// The potion, such as `minecraft:swiftness`.
    pub potion: Option<String>,
    /// Effects beside those of the potion.
    pub custom_effects: Vec<EffectInstance>,
    /// The RGB colour in place of that of the effects.
    pub custom_color: Option<u32>,
    /// What every duration is multiplied by, when the item changes it.
    pub duration_scale: Option<f32>,
}
