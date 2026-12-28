//! Item stacks with their components: what an inventory holds, what a container holds and what
//! a menu shows.
//!
//! An [`Item`] is an item of the game with a count, a damage and other changed components. The
//! builders cover the common ones. [`Item::component`] sets any other, as vanilla stores it.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! let sword = Item::new("diamond_sword")
//!     .name(text!("Spark").color("gold"))
//!     .lore(Text::plain("Lobby weapon"))
//!     .damage(12);
//! assert_eq!(sword.id(), "diamond_sword");
//! assert_eq!(sword.name_text().as_deref(), Some("Spark"));
//! ```

mod data;
mod equipment;
mod text_tag;
#[cfg_attr(
    not(orewyn_worlds),
    allow(dead_code, reason = "used by the inventory and menu calls")
)]
mod wire;

use alloc::string::String;
use alloc::vec::Vec;

use orewyn_shared::world::tag::{Compound, Tag};

use crate::npcs::Skin;
use crate::text::Text;

pub use equipment::EquipmentSlot;
pub(crate) use wire::{entries, pack};
#[cfg(orewyn_worlds)]
pub(crate) use wire::{packed, unpack};

/// The slots of a player's inventory, numbered as the client's window numbers them.
pub mod slot {
    /// The helmet.
    pub const HEAD: u8 = 5;
    /// The chestplate or elytra.
    pub const CHEST: u8 = 6;
    /// The leggings.
    pub const LEGS: u8 = 7;
    /// The boots.
    pub const FEET: u8 = 8;
    /// The off hand.
    pub const OFF_HAND: u8 = 45;

    /// The hotbar slot `n`, 0 to 8 from the left.
    #[must_use]
    pub const fn hotbar(n: u8) -> u8 {
        36 + n
    }

    /// The slot `n` of the main part, 0 to 26 from the top left.
    #[must_use]
    pub const fn main(n: u8) -> u8 {
        9 + n
    }
}

/// A stack of one item.
#[derive(Debug, Clone, PartialEq)]
pub struct Item {
    id: String,
    count: u8,
    damage: u32,
    components: Compound,
}

impl Item {
    /// One of the vanilla item `id`, such as `stone` (`minecraft:` can come first).
    #[must_use]
    pub fn new(id: &str) -> Self {
        Self {
            id: id.into(),
            count: 1,
            damage: 0,
            components: Compound::new(),
        }
    }

    /// How many: 1 to the item's limit in an inventory or a container, 1 to 99 in a menu.
    #[must_use]
    pub const fn count(mut self, count: u8) -> Self {
        self.count = count;
        self
    }

    /// How much of the durability is used up.
    #[must_use]
    pub const fn damage(mut self, damage: u32) -> Self {
        self.damage = damage;
        self
    }

    /// The name, instead of the vanilla one.
    #[must_use]
    pub fn name(self, name: Text) -> Self {
        self.component("minecraft:item_name", text_tag::write(name))
    }

    /// Adds a line below the name.
    #[must_use]
    pub fn lore(mut self, line: Text) -> Self {
        let lines = self
            .components
            .entry("minecraft:lore".into())
            .or_insert_with(|| Tag::List(Vec::new()));
        if let Tag::List(lines) = lines {
            lines.push(text_tag::write(line));
        }
        self
    }

    /// The strings of `custom_model_data`, which a resource pack picks a model by.
    #[must_use]
    pub fn model_data(self, strings: &[&str]) -> Self {
        let strings = strings.iter().map(|s| Tag::String((*s).into())).collect();
        let data = Compound::from([("strings".into(), Tag::List(strings))]);
        self.component("minecraft:custom_model_data", Tag::Compound(data))
    }

    /// The model of the item, such as `acme:key`, from a resource pack.
    #[must_use]
    pub fn model(self, id: &str) -> Self {
        self.component("minecraft:item_model", Tag::String(id.into()))
    }

    /// The player whose head a `player_head` shows, by name.
    #[must_use]
    pub fn head_of(self, player: &str) -> Self {
        let profile = Compound::from([("name".into(), Tag::String(player.into()))]);
        self.component("minecraft:profile", Tag::Compound(profile))
    }

    /// The skin that a `player_head` shows, from a signed `textures` property.
    #[must_use]
    pub fn head_skin(self, skin: &Skin) -> Self {
        let textures = Compound::from([
            ("name".into(), Tag::String("textures".into())),
            ("value".into(), Tag::String(skin.value.clone())),
            ("signature".into(), Tag::String(skin.signature.clone())),
        ]);
        let properties = Tag::List(alloc::vec![Tag::Compound(textures)]);
        let profile = Compound::from([("properties".into(), properties)]);
        self.component("minecraft:profile", Tag::Compound(profile))
    }

    /// Sets a component by its ID, such as `minecraft:custom_data`, in the form in which
    /// vanilla stores it. Set the damage with [`Item::damage`].
    #[must_use]
    pub fn component(mut self, id: &str, value: Tag) -> Self {
        self.components.insert(id.into(), value);
        self
    }

    /// Takes a default component away, as `!` does in a command: without
    /// `minecraft:max_stack_size`, the item does not stack.
    #[must_use]
    pub fn without(mut self, id: &str) -> Self {
        let id = if id.contains(':') {
            String::from(id)
        } else {
            alloc::format!("minecraft:{id}")
        };
        self.components.remove(&id);
        let removed = alloc::format!("!{id}");
        self.components
            .insert(removed, Tag::Compound(Compound::new()));
        self
    }

    /// The item's ID. An item that the instance gave has the `minecraft:` in front.
    #[must_use]
    pub fn id(&self) -> &str {
        &self.id
    }

    /// Whether it is the item `id`, with or without `minecraft:` on either side.
    #[must_use]
    pub fn is(&self, id: &str) -> bool {
        let short = |s| str::strip_prefix(s, "minecraft:").unwrap_or(s);
        short(&self.id) == short(id)
    }

    /// How many.
    #[must_use]
    pub const fn amount(&self) -> u8 {
        self.count
    }

    /// How much of the durability is used up.
    #[must_use]
    pub const fn used_durability(&self) -> u32 {
        self.damage
    }

    /// A changed component, if the item has it.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&Tag> {
        self.components.get(id)
    }

    /// Every changed component with its ID, such as for writing the item as NBT. The damage
    /// is not one of them: see [`Item::used_durability`].
    pub fn components(&self) -> impl Iterator<Item = (&str, &Tag)> {
        self.components
            .iter()
            .map(|(id, value)| (id.as_str(), value))
    }

    /// The words of the name that a plugin or an anvil gave the item.
    #[must_use]
    pub fn name_text(&self) -> Option<String> {
        ["minecraft:custom_name", "minecraft:item_name"]
            .iter()
            .find_map(|id| self.get(id))
            .map(text_tag::words)
    }
}
