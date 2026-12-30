//! One item of the vanilla registry and where it can be worn.

use serde::{Deserialize, Serialize};

use super::{Food, Resists, Tool};
use crate::model::EquipmentSlot;

/// Where an item can be worn.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[allow(missing_docs, reason = "the names are the slots")]
pub enum Equip {
    Head,
    Chest,
    Legs,
    Feet,
    OffHand,
}

/// One item of the vanilla registry, with the defaults of its components.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ItemKind {
    /// `minecraft:stick`.
    pub name: String,
    /// The ID in the item registry.
    pub id: i32,
    /// The most in one stack, 1 to 99.
    pub max_stack: u8,
    /// The durability; 0 for an item that takes no damage.
    pub max_damage: u32,
    /// Where it is worn.
    pub equip: Option<Equip>,
    /// Whether a right click puts it on: the `swappable` field of the `equippable` component.
    #[serde(default)]
    pub swappable: bool,
    /// The sound of putting it on, without `minecraft:`.
    #[serde(default)]
    pub equip_sound: Option<String>,
    /// The slot that shears take it off, and the sound of that without `minecraft:`: the
    /// `can_be_sheared` and `shearing_sound` fields of the `equippable` component.
    #[serde(default)]
    pub sheared: Option<(EquipmentSlot, String)>,
    /// Who wears it can glide: the `glider` component.
    #[serde(default)]
    pub glider: bool,
    /// How it mines.
    pub tool: Option<Tool>,
    /// The items that repair it at an anvil: the `repairable` component.
    #[serde(default)]
    pub repairable: Vec<String>,
    /// How long it burns in a furnace, in ticks; 0 for no fuel.
    pub fuel: u32,
    /// How many brews it fuels in a brewing stand; 0 for no fuel of one.
    #[serde(default)]
    pub brewing_uses: u16,
    /// The chance in percent that a composter gains a layer from it; 0 for an item that does
    /// not compost.
    #[serde(default)]
    pub compost: u8,
    /// The `jukebox_playable` component: the song that a jukebox plays from it.
    #[serde(default)]
    pub song: Option<Song>,
    /// The `dye` component: the colour, numbered as vanilla's `DyeColor`.
    #[serde(default)]
    pub dye: Option<u8>,
    /// The `provides_trim_material` component: the trim that it gives at a smithing table.
    #[serde(default)]
    pub trim_material: Option<String>,
    /// The `food` component.
    #[serde(default)]
    pub food: Option<Food>,
    /// The `instrument` component: the name of what a goat horn plays.
    #[serde(default)]
    pub instrument: Option<String>,
    /// The default `attribute_modifiers` component.
    #[serde(default)]
    pub modifiers: Vec<super::ItemModifier>,
    /// The default `damage_resistant` component.
    #[serde(default)]
    pub resists: Resists,
    /// What is left in the slot after it is used in crafting or as fuel.
    pub remainder: Option<String>,
}

/// A song of the `jukebox_song` registry.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct Song {
    /// Its number in the registry that clients hold.
    pub id: i32,
    /// How long a jukebox plays it, in ticks.
    pub ticks: u32,
    /// What a comparator reads from a jukebox that holds it.
    pub output: u8,
}

impl ItemKind {
    /// An item with no special component.
    #[must_use]
    pub fn plain(name: impl Into<String>, id: i32, max_stack: u8) -> Self {
        Self {
            name: name.into(),
            id,
            max_stack,
            max_damage: 0,
            equip: None,
            swappable: false,
            equip_sound: None,
            sheared: None,
            glider: false,
            tool: None,
            repairable: Vec::new(),
            fuel: 0,
            brewing_uses: 0,
            compost: 0,
            song: None,
            dye: None,
            trim_material: None,
            instrument: None,
            food: None,
            modifiers: Vec::new(),
            resists: Resists::default(),
            remainder: None,
        }
    }
}

impl From<Equip> for EquipmentSlot {
    fn from(at: Equip) -> Self {
        match at {
            Equip::Head => Self::Head,
            Equip::Chest => Self::Chest,
            Equip::Legs => Self::Legs,
            Equip::Feet => Self::Feet,
            Equip::OffHand => Self::OffHand,
        }
    }
}

/// An entry of the `instrument` registry, or one that an item holds itself.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct Instrument {
    /// The sound event, such as `minecraft:item.goat_horn.sound.0`.
    pub sound: String,
    /// How long a use of it lasts, in ticks, which is also its cooldown.
    pub ticks: u32,
    /// How far it is heard, in blocks.
    pub range: f32,
}
