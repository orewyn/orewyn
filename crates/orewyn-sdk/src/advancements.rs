//! Advancements (`host:advancements`): add your own beside vanilla's, and list those that
//! there are. Adding needs the permission `host:advancements/write`, listing
//! `host:advancements/read`, and both a world-aware plugin world.
//!
//! [`Ctx::advancements`](crate::ctx::Ctx::advancements) gives each advancement with its parent
//! and criteria, so that a plugin can grant or revoke a part of a tree.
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

use alloc::string::String;
use alloc::vec::Vec;

/// One advancement of the tree.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct ListedAdvancement {
    /// Its ID, such as `minecraft:story/root`.
    pub id: String,
    /// The advancement above it, or `None` for the top of a tree.
    pub parent: Option<String>,
    /// The names of its criteria.
    pub criteria: Vec<String>,
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::ListedAdvancement;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::world::host::advancements::{read, tree};

    impl Ctx {
        /// Adds the advancement `id`, or replaces yours of that ID, with `json` in the
        /// form of vanilla's data. The `minecraft` namespace is vanilla's, unless the
        /// config turns `vanilla:advancements` off: then you can add as many under it as
        /// vanilla has.
        ///
        /// # Errors
        ///
        /// When the host cannot show or award the advancement, or the permission is
        /// missing.
        pub fn add_advancement(&mut self, id: &str, json: &str) -> Result<(), Error> {
            Ok(tree::add(id, json)?)
        }

        /// Every advancement that the server awards, vanilla's and those of plugins, in the
        /// order of their IDs. The list is long. Ask when you need it, not each tick.
        ///
        /// # Errors
        ///
        /// When the instance has no advancements, or the permission is missing.
        pub fn advancements(&self) -> Result<Vec<ListedAdvancement>, Error> {
            let nodes = read::all()?.into_iter().map(|node| ListedAdvancement {
                id: node.id,
                parent: node.parent,
                criteria: node.criteria,
            });
            Ok(nodes.collect())
        }
    }
}
