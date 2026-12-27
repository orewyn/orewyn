//! Recipes (`host:recipes`). With `host:recipes/write`, add crafting, cooking, stonecutting
//! and smithing recipes, remove vanilla ones, and turn on vanilla's crafting and stonecutting
//! recipes while `vanilla:crafting` is off. With `host:recipes/read`, ask what the
//! recipes of the instance make. Both need a world-aware plugin world.
//!
//! Edit in a reaction to [`orewyn:recipe/load`](crate::events::RecipeLoad). The host keeps the
//! edits of each plugin, so doing one again changes nothing, and drops them when the plugin is
//! reloaded or removed. Of two plugins that add one ID, the one whose ID sorts last wins. A
//! plugin's recipe is tried before vanilla's, so it wins for the same items.
//!
//! The JSON is that of vanilla's data. The types are `crafting_shaped`, `crafting_shapeless`,
//! `smelting`, `blasting`, `smoking`, `campfire_cooking`, `stonecutting` and
//! `smithing_transform`.
//!
//! ```
//! use orewyn::events::{Reaction, RecipeLoad};
//! use orewyn::prelude::*;
//!
//! fn load(ctx: &mut Ctx, _event: &Reaction<'_, RecipeLoad>) -> Result<(), Error> {
//!     ctx.remove_recipe("minecraft:oak_planks")?;
//!     ctx.add_recipe(
//!         "my_plugin:easy_diamond",
//!         r#"{"type":"minecraft:crafting_shapeless","ingredients":["minecraft:dirt"],
//!             "result":{"id":"minecraft:diamond"}}"#,
//!     )
//! }
//! # let _ = load;
//! ```

/// A station that cooks, which has recipes of its own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cooker {
    /// A furnace: `smelting`.
    Furnace,
    /// A blast furnace: `blasting`.
    BlastFurnace,
    /// A smoker: `smoking`.
    Smoker,
    /// A campfire or soul campfire: `campfire_cooking`.
    Campfire,
}

#[cfg(orewyn_worlds)]
mod calls {
    use super::Cooker;
    use crate::blocks::Smelted;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::items::unpack;
    use crate::world::host::recipes::{edit, read};

    impl Ctx {
        /// Adds the recipe `id`, or replaces the recipe of that ID, with `json` in the form of
        /// vanilla's data.
        ///
        /// # Errors
        ///
        /// When the JSON is not a recipe that the host can do, or the permission is missing.
        pub fn add_recipe(&mut self, id: &str, json: &str) -> Result<(), Error> {
            Ok(edit::add(id, json)?)
        }

        /// What the recipes of the instance make of one `item`, such as `minecraft:potato`,
        /// in `cooker`. It is `None` if no recipe takes it. Recipes that plugins added are in,
        /// from the tick after they were added.
        ///
        /// A plugin that claims a station with `#[orewyn::smelt]` can answer with this for
        /// what its own recipes do not take.
        ///
        /// ```
        /// use orewyn::blocks::Smelted;
        /// use orewyn::prelude::*;
        /// use orewyn::recipe::Cooker;
        ///
        /// fn smelt(ctx: &mut Ctx, input: &str) -> Option<Smelted> {
        ///     ctx.cooking_recipe(Cooker::Furnace, input).ok().flatten()
        /// }
        /// # let _ = smelt;
        /// ```
        ///
        /// # Errors
        ///
        /// When there is no such item or the permission is missing.
        pub fn cooking_recipe(
            &mut self,
            cooker: Cooker,
            item: &str,
        ) -> Result<Option<Smelted>, Error> {
            let kind = match cooker {
                Cooker::Furnace => "smelting",
                Cooker::BlastFurnace => "blasting",
                Cooker::Smoker => "smoking",
                Cooker::Campfire => "campfire_cooking",
            };
            let Some(answer) = read::cooking(kind, item)? else {
                return Ok(None);
            };
            let becomes = unpack(&answer.becomes)?.into_iter().next();
            Ok(becomes.map(|(_, becomes)| Smelted {
                becomes,
                time: answer.time,
                experience: answer.experience,
            }))
        }

        /// Turns on the vanilla recipes of one `kind` while `vanilla:crafting` is off. The
        /// kind `crafting` is every type of the crafting grid, with dyeing and repairing. The
        /// other kind is `stonecutting`.
        ///
        /// They stay vanilla's, so any plugin can remove one, or add another under its ID.
        /// A kind is on while at least one plugin has it on, so call this in
        /// `orewyn:recipe/load`. With `vanilla:crafting` on it changes nothing.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn load(ctx: &mut Ctx) -> Result<(), Error> {
        ///     ctx.turn_on_vanilla_recipes("crafting")?;
        ///     ctx.turn_on_vanilla_recipes("stonecutting")
        /// }
        /// # let _ = load;
        /// ```
        ///
        /// # Errors
        ///
        /// When there is no such kind or the permission is missing.
        pub fn turn_on_vanilla_recipes(&mut self, kind: &str) -> Result<(), Error> {
            Ok(edit::turn_on_vanilla(kind)?)
        }

        /// Removes the vanilla recipe `id`, such as `minecraft:oak_door`.
        ///
        /// # Errors
        ///
        /// When there is no such recipe or the permission is missing.
        pub fn remove_recipe(&mut self, id: &str) -> Result<(), Error> {
            Ok(edit::remove(id)?)
        }
    }
}
