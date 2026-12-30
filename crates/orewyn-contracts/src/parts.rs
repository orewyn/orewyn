//! The parts of vanilla survival that `[plugins]` turns off one by one
//! ([ADR-0555](../../../docs/adr/ADR-0555-each-part-of-survival-has-a-switch.md)). This is the
//! only place that knows their IDs.

use std::collections::BTreeMap;

use crate::plugin::error::ManifestError;
use crate::plugin::{PluginId, Toggles};

/// A part of vanilla survival.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    /// What mobs do, and which mobs appear by themselves.
    Mobs,
    /// Circuits, pistons, hoppers and dispensers.
    Redstone,
    /// Plants, leaves, grass, ice and snow, dripstone and bone meal.
    Growth,
    /// Fire that burns out and spreads, and lava that sets things alight.
    Fire,
    /// Copper that ages.
    Copper,
    /// The vanilla recipes and the work of the crafting stations.
    Crafting,
    /// Exhaustion, starving, healing by food and eating's food.
    Hunger,
    /// The day cycle and weather that changes by itself.
    Daylight,
    /// Beds: lying down, the respawn point that a bed sets and the night that sleepers skip.
    Sleep,
    /// Vanilla's advancements.
    Advancements,
    /// Vanilla's counting of statistics.
    Statistics,
    /// Recipes that unlock by themselves.
    RecipeBook,
    /// Lighting and linking portals.
    Portals,
    /// Loot in containers of structures.
    Loot,
    /// What fishing brings.
    Fishing,
    /// Bees that go into hives and come out by themselves, and the harvest of a full hive.
    Hives,
    /// Vanilla commands that change a game, functions and command blocks.
    Commands,
    /// The trade of villagers.
    Trading,
    /// The monster spawners, which `vanilla:mobs` turns off too.
    Spawners,
    /// The totem of undying of players.
    Totem,
}

impl Part {
    /// The ID that `[plugins]` names the part by.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::Mobs => "vanilla:mobs",
            Self::Redstone => "vanilla:redstone",
            Self::Growth => "vanilla:growth",
            Self::Fire => "vanilla:fire",
            Self::Copper => "vanilla:copper",
            Self::Crafting => "vanilla:crafting",
            Self::Hunger => "vanilla:hunger",
            Self::Daylight => "vanilla:daylight",
            Self::Sleep => "vanilla:sleep",
            Self::Advancements => "vanilla:advancements",
            Self::Statistics => "vanilla:statistics",
            Self::RecipeBook => "vanilla:recipe-book",
            Self::Portals => "vanilla:portals",
            Self::Loot => "vanilla:loot",
            Self::Fishing => "vanilla:fishing",
            Self::Hives => "vanilla:hives",
            Self::Commands => "vanilla:commands",
            Self::Trading => "vanilla:trading",
            Self::Spawners => "vanilla:spawners",
            Self::Totem => "vanilla:totem",
        }
    }

    const fn bit(self) -> u32 {
        1 << (self as u32)
    }

    const ALL: [Self; 20] = [
        Self::Mobs,
        Self::Redstone,
        Self::Growth,
        Self::Fire,
        Self::Copper,
        Self::Crafting,
        Self::Hunger,
        Self::Daylight,
        Self::Sleep,
        Self::Advancements,
        Self::Statistics,
        Self::RecipeBook,
        Self::Portals,
        Self::Loot,
        Self::Fishing,
        Self::Hives,
        Self::Commands,
        Self::Trading,
        Self::Spawners,
        Self::Totem,
    ];
}

/// Which parts are on. All are by default.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Parts {
    off: u32,
}

impl Parts {
    /// The parts that the `[plugins]` entries of a config leave on.
    ///
    /// # Errors
    ///
    /// A key is not a plugin ID.
    pub fn of(toggles: &BTreeMap<String, bool>) -> Result<Self, ManifestError> {
        let toggles = Toggles::new(toggles.iter().map(|(k, v)| (k.as_str(), *v)))?;
        Ok(Self::from(&toggles))
    }

    /// Whether the part is on.
    #[must_use]
    pub const fn on(self, part: Part) -> bool {
        self.off & part.bit() == 0
    }
}

impl From<&Toggles> for Parts {
    fn from(toggles: &Toggles) -> Self {
        let off = Part::ALL
            .into_iter()
            .filter(|part| {
                let id = part.id().parse::<PluginId>();
                id.is_ok_and(|id| !toggles.enabled(&id))
            })
            .fold(0, |off, part| off | part.bit());
        Self { off }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, reason = "a test")]
mod tests {
    use super::*;

    #[test]
    fn each_part_turns_off_alone() {
        for part in Part::ALL {
            let entries = BTreeMap::from([(part.id().to_owned(), false)]);
            let parts = Parts::of(&entries).unwrap();
            for other in Part::ALL {
                assert_eq!(parts.on(other), other != part, "{part:?} {other:?}");
            }
        }
        assert!(Part::ALL.into_iter().all(|p| Parts::default().on(p)));
    }
}
