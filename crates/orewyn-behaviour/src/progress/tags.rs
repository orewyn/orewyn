use orewyn_datapack::{RegistryTags, Tag};

use crate::vanilla::progress::Id;

/// A registry whose tags advancement conditions can name.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
#[non_exhaustive]
pub enum TagKind {
    /// `#...` in an item list.
    Item,
    /// Block tags.
    Block,
    /// Entity type tags.
    EntityType,
    /// Damage type tags.
    DamageType,
    /// Biome tags.
    Biome,
    /// Enchantment tags.
    Enchantment,
    /// Registries without tags, such as recipes or loot tables.
    None,
}

impl TagKind {
    const DIRS: [(Self, &'static str); 6] = [
        (Self::Item, "item"),
        (Self::Block, "block"),
        (Self::EntityType, "entity_type"),
        (Self::DamageType, "damage_type"),
        (Self::Biome, "worldgen/biome"),
        (Self::Enchantment, "enchantment"),
    ];
}

/// The shared tags that advancements can name.
#[derive(Debug, Default)]
pub struct Tags([RegistryTags; 6]);

impl Tags {
    /// The tags of `all` that advancements can name.
    #[must_use]
    pub fn of(all: &orewyn_datapack::Tags) -> Self {
        Self(TagKind::DIRS.map(|(_, registry)| all.registry(registry)))
    }

    /// A tag; `None` when it is not known.
    #[must_use]
    pub fn get(&self, kind: TagKind, tag: &Id) -> Option<&Tag> {
        let place = TagKind::DIRS.iter().position(|(k, _)| *k == kind)?;
        self.0.get(place)?.get(tag.as_str())
    }
}
