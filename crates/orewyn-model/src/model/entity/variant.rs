//! The synchronised registries whose entries an entity names.

/// The registry of a [`MetadataValue::Variant`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub enum VariantRegistry {
    /// `minecraft:cat_variant`.
    Cat,
    /// `minecraft:chicken_variant`.
    Chicken,
    /// `minecraft:cow_variant`.
    Cow,
    /// `minecraft:frog_variant`.
    Frog,
    /// `minecraft:pig_variant`.
    Pig,
    /// `minecraft:wolf_variant`.
    Wolf,
    /// `minecraft:zombie_nautilus_variant`.
    ZombieNautilus,
}

impl VariantRegistry {
    /// Its registry, without `minecraft:`.
    #[must_use]
    pub fn id(self) -> &'static str {
        match self {
            Self::Cat => "cat_variant",
            Self::Chicken => "chicken_variant",
            Self::Cow => "cow_variant",
            Self::Frog => "frog_variant",
            Self::Pig => "pig_variant",
            Self::Wolf => "wolf_variant",
            Self::ZombieNautilus => "zombie_nautilus_variant",
        }
    }
}
