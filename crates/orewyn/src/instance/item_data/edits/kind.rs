//! The kinds of vanilla recipes that a plugin turns on.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::instance::item_data) enum Kind {
    /// Every type of the crafting grid, those that read components too.
    Crafting,
    Stonecutting,
    Smelting,
    Blasting,
    Smoking,
    Campfire,
}

impl Kind {
    pub(super) fn named(name: &str) -> Result<Self, String> {
        match name {
            "crafting" => Ok(Self::Crafting),
            "stonecutting" => Ok(Self::Stonecutting),
            "smelting" => Ok(Self::Smelting),
            "blasting" => Ok(Self::Blasting),
            "smoking" => Ok(Self::Smoking),
            "campfire_cooking" => Ok(Self::Campfire),
            _ => Err(format!(
                "`{name}` is no kind of vanilla recipes: `crafting`, `stonecutting`, \
                 `smelting`, `blasting`, `smoking` or `campfire_cooking`"
            )),
        }
    }

    /// The kind of a recipe of the data, `None` for one that no plugin turns on.
    pub(in crate::instance::item_data) fn of(recipe: &Value) -> Option<Self> {
        match recipe.get("type")?.as_str()? {
            crafting if crafting.starts_with("minecraft:crafting_") => Some(Self::Crafting),
            other => Self::named(other.strip_prefix("minecraft:")?).ok(),
        }
    }
}
