//! Loot tables (`host:loot/tables`): read vanilla's, add and change tables, and roll them.
//! Needs the permission `host:loot/write` and a world-aware plugin world.
//!
//! Edit in a reaction to [`orewyn:loot/load`](crate::events::LootLoad). The host keeps the
//! edits of each plugin, so doing one again changes nothing. The host drops them when the plugin
//! is reloaded or removed. Two plugins that add pools to one table both keep theirs. Of two that
//! replace one table, the one whose ID sorts last wins.
//!
//! ```
//! use orewyn::events::{LootLoad, Reaction};
//! use orewyn::prelude::*;
//!
//! fn load(ctx: &mut Ctx, _event: &Reaction<'_, LootLoad>) -> Result<(), Error> {
//!     ctx.add_loot_pool(
//!         "minecraft:chests/simple_dungeon",
//!         "emeralds",
//!         r#"{"rolls":1,"entries":[{"type":"minecraft:item","name":"minecraft:emerald"}]}"#,
//!     )
//! }
//! # let _ = load;
//! ```

use alloc::string::String;

/// One stack that a roll gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LootStack {
    /// The item, such as `minecraft:stick`.
    pub item: String,
    /// How many.
    pub count: u32,
    /// The components that differ from the item's defaults, as JSON.
    pub components: String,
}

/// What a container is filled with ([`Ctx::fill_loot`](crate::Ctx::fill_loot) and
/// `#[orewyn::fill_loot]`).
#[derive(Debug, Clone, PartialEq)]
pub struct ContainerLoot {
    /// The loot table, such as `minecraft:chests/simple_dungeon`.
    pub table: String,
    /// The loot seed. The seed 0 draws from the random sequence of the table.
    pub seed: i64,
    /// The looter's luck. In a fill that you ask for, that of the opener is added.
    pub luck: f32,
}

#[cfg(orewyn_worlds)]
pub use context::{LootContext, LootMob};

#[cfg(orewyn_worlds)]
mod context;

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::string::{String, ToString};
    use alloc::vec::Vec;

    use super::{ContainerLoot, LootStack};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::items::Item;
    use crate::world::host::loot::tables;
    use crate::{BlockPos, Uuid, Vec3};

    fn stacks(lines: &str) -> Result<Vec<LootStack>, Error> {
        let stack = |line: &str| {
            let mut fields = line.splitn(3, '\t');
            Some(LootStack {
                item: fields.next()?.to_string(),
                count: fields.next()?.parse().ok()?,
                components: fields.next()?.to_string(),
            })
        };
        lines
            .lines()
            .map(|l| stack(l).ok_or_else(|| Error::new("the answer of a loot roll is not valid")))
            .collect()
    }

    fn wit(loot: &ContainerLoot) -> tables::ContainerLoot {
        tables::ContainerLoot {
            table: loot.table.clone(),
            seed: loot.seed,
            luck: loot.luck,
        }
    }

    impl Ctx {
        /// Fills the container block at `at` as vanilla does, at the end of the tick. The loot
        /// spreads over the free slots, and the block loses its loot table. `None` takes the
        /// table and seed of the container itself, both halves of a large chest. With an
        /// `opener` their luck counts, and they get the advancement trigger for container loot.
        ///
        /// # Errors
        ///
        /// A stale handle, or the permission is missing.
        pub fn fill_loot(
            &mut self,
            world: WorldHandle,
            at: BlockPos,
            loot: Option<&ContainerLoot>,
            opener: Option<PlayerHandle>,
        ) -> Result<(), Error> {
            let loot = loot.map(wit);
            let opener = opener.map(PlayerHandle::to_wit);
            let BlockPos { x, y, z } = at;
            Ok(tables::fill(
                world.to_wit(),
                x,
                y,
                z,
                loot.as_ref(),
                opener,
            )?)
        }

        /// As [`fill_loot`](Self::fill_loot), for a chest or hopper minecart or a chest boat.
        ///
        /// # Errors
        ///
        /// A stale handle, or the permission is missing.
        pub fn fill_entity_loot(
            &mut self,
            world: WorldHandle,
            uuid: Uuid,
            loot: Option<&ContainerLoot>,
            opener: Option<PlayerHandle>,
        ) -> Result<(), Error> {
            let loot = loot.map(wit);
            let opener = opener.map(PlayerHandle::to_wit);
            let uuid = uuid.to_string();
            Ok(tables::fill_entity(
                world.to_wit(),
                &uuid,
                loot.as_ref(),
                opener,
            )?)
        }

        /// The vanilla table `table` as JSON, without any edit.
        ///
        /// # Errors
        ///
        /// When there is no such table or the permission is missing.
        pub fn vanilla_loot_table(&self, table: &str) -> Result<String, Error> {
            Ok(tables::vanilla(table)?)
        }

        /// Adds `table`, or replaces it, with `json` in the form of vanilla's data.
        ///
        /// # Errors
        ///
        /// When the JSON is not a table that the host can run, or the permission is missing.
        pub fn set_loot_table(&mut self, table: &str, json: &str) -> Result<(), Error> {
            Ok(tables::set(table, json)?)
        }

        /// Appends the pool `json` to `table`. `name` tells your pools apart: the same name
        /// again replaces the pool.
        ///
        /// # Errors
        ///
        /// When there is no such table, the host cannot run the pool, or the permission is
        /// missing.
        pub fn add_loot_pool(&mut self, table: &str, name: &str, json: &str) -> Result<(), Error> {
            Ok(tables::add_pool(table, name, json)?)
        }

        /// One roll of `table` for a fishing line, as vanilla rolls a catch, such as
        /// `minecraft:gameplay/fishing`. `table` can also be written out as SNBT or JSON. `tool` is the rod, `open_water` decides treasure and
        /// `at` is where the bobber is.
        ///
        /// # Errors
        ///
        /// When there is no such table, the world handle is stale or the permission is
        /// missing.
        pub fn roll_fishing(
            &mut self,
            world: WorldHandle,
            table: &str,
            tool: Option<&Item>,
            luck: i32,
            open_water: bool,
            at: impl Into<Vec3>,
        ) -> Result<Vec<Item>, Error> {
            let Vec3 { x, y, z } = at.into();
            let tool = crate::inventory::packed_from(tool.map_or(&[], core::slice::from_ref))?;
            let rolled =
                tables::roll_fishing(world.to_wit(), table, &tool, luck, open_water, x, y, z)?;
            let items = crate::items::unpack(&rolled)?;
            Ok(items.into_iter().map(|(_, item)| item).collect())
        }

        /// One roll of `table` with the loot seed `seed` and no context. `table` is an ID or a
        /// written out table. Conditions on a
        /// tool, an entity or a place are false.
        ///
        /// # Errors
        ///
        /// When there is no such table or the permission is missing.
        pub fn roll_loot(&mut self, table: &str, seed: i64) -> Result<Vec<LootStack>, Error> {
            stacks(&tables::roll(table, seed)?)
        }
    }
}
