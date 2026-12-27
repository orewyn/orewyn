//! The kinds of vanilla recipes that a plugin turns on while `vanilla:crafting` is off.

use serde_json::Value;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(in crate::instance::item_data) enum Kind {
    /// Every type of the crafting grid, those that read components too.
    Crafting,
    Stonecutting,
}

impl Kind {
    pub(super) fn named(name: &str) -> Result<Self, String> {
        match name {
            "crafting" => Ok(Self::Crafting),
            "stonecutting" => Ok(Self::Stonecutting),
            _ => Err(format!(
                "`{name}` is no kind of vanilla recipes: `crafting` or `stonecutting`"
            )),
        }
    }

    /// The kind of a recipe of the data, `None` for one that no plugin turns on.
    pub(in crate::instance::item_data) fn of(recipe: &Value) -> Option<Self> {
        let kind = recipe.get("type")?.as_str()?;
        if kind.starts_with("minecraft:crafting_") {
            Some(Self::Crafting)
        } else {
            (kind == "minecraft:stonecutting").then_some(Self::Stonecutting)
        }
    }
}
