//! Recipes (`host:recipes/edit`): add crafting, cooking, stonecutting and smithing recipes,
//! and remove vanilla ones. Needs the permission `host:recipes/write` and a world-aware plugin
//! world.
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

#[cfg(orewyn_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::recipes::edit;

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
