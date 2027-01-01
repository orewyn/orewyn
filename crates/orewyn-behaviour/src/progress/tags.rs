use std::collections::{BTreeMap, BTreeSet};

use crate::vanilla::progress::{Error, Id};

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

/// Tags with nested tags resolved.
#[derive(Debug, Default)]
pub struct Tags(BTreeMap<(TagKind, Id), BTreeSet<Id>>);

impl Tags {
    /// The tags of `all` that advancements can name.
    ///
    /// # Errors
    ///
    /// Fails when a tag or a member is no identifier.
    pub fn of(all: &orewyn_datapack::Tags) -> Result<Self, Error> {
        let mut tags = Self::default();
        for (kind, registry) in TagKind::DIRS {
            for (name, members) in all.of(registry) {
                let members = members.iter().map(|m| Id::parse(m));
                tags.0
                    .insert((kind, Id::parse(name)?), members.collect::<Result<_, _>>()?);
            }
        }
        Ok(tags)
    }

    /// The members of a tag; `None` when the tag is not known.
    #[must_use]
    pub fn get(&self, kind: TagKind, tag: &Id) -> Option<&BTreeSet<Id>> {
        self.0.get(&(kind, tag.clone()))
    }
}
