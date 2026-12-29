//! What a dropped item survives: the `damage_resistant` component.

use serde::{Deserialize, Serialize};

/// The dangers of dropped items that an item survives.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Resists {
    /// Fire and lava.
    pub fire: bool,
    /// Explosions.
    pub explosion: bool,
    /// Cactus.
    pub cactus: bool,
}

impl Resists {
    /// What the `types` of the component name: damage types and tags of them.
    // ponytail: only vanilla's two tags are known, so a data pack's own tag or change to
    // one does nothing. Upgrade path: the damage type tags of the data.
    #[must_use]
    pub fn named<'a>(types: impl IntoIterator<Item = &'a str>) -> Self {
        let mut found = Self::default();
        for name in types {
            match name {
                "#minecraft:is_fire" | "minecraft:in_fire" | "minecraft:lava" => found.fire = true,
                "#minecraft:is_explosion" | "minecraft:explosion" => found.explosion = true,
                "minecraft:cactus" => found.cactus = true,
                _ => {}
            }
        }
        found
    }
}
