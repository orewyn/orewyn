//! Advancements (`host:advancements/tree`): add your own beside vanilla's. Needs the
//! permission `host:advancements/write` and a world-aware plugin world.
//!
//! Add in a reaction to [`orewyn:advancement/load`](crate::events::AdvancementLoad). The host
//! keeps the advancements of each plugin, so adding one again changes nothing. The host drops them
//! when the plugin is reloaded or removed. Players keep their progress. They complete from the
//! same deeds as vanilla's.
//!
//! The JSON is that of a vanilla data pack. Its rewards give experience, recipes and loot
//! tables themselves. A `function` reward raises
//! [`orewyn:advancement/reward`](crate::events::AdvancementReward), for a plugin to act on.
//!
//! ```
//! use orewyn::events::{AdvancementLoad, Reaction};
//! use orewyn::prelude::*;
//!
//! fn load(ctx: &mut Ctx, _event: &Reaction<'_, AdvancementLoad>) -> Result<(), Error> {
//!     ctx.add_advancement(
//!         "example:first_stick",
//!         r#"{
//!             "parent": "minecraft:story/root",
//!             "display": {
//!                 "icon": {"id": "minecraft:stick"},
//!                 "title": "A stick",
//!                 "description": "Hold a stick"
//!             },
//!             "criteria": {"stick": {
//!                 "trigger": "minecraft:inventory_changed",
//!                 "conditions": {"items": [{"items": "minecraft:stick"}]}
//!             }},
//!             "rewards": {"experience": 5}
//!         }"#,
//!     )
//! }
//! # let _ = load;
//! ```

#[cfg(orewyn_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::advancements::tree;

    impl Ctx {
        /// Adds the advancement `id`, or replaces yours of that ID, with `json` in the
        /// form of vanilla's data. The `minecraft` namespace is vanilla's, unless the
        /// config turns `vanilla:advancements` off: then you may add as many under it as
        /// vanilla has.
        ///
        /// # Errors
        ///
        /// When the host cannot show or award the advancement, or the permission is
        /// missing.
        pub fn add_advancement(&mut self, id: &str, json: &str) -> Result<(), Error> {
            Ok(tree::add(id, json)?)
        }
    }
}
