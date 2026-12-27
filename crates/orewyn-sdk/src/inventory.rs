//! What players carry and what containers hold (`host:inventory`). Reads answer as of the
//! start of this tick. Changes apply after this tick's calls, in the order asked.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn kit(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     ctx.clear_inventory(player)?;
//!     ctx.set_slot(player, slot::HEAD, Some(&Item::new("iron_helmet")))?;
//!     ctx.give_items(player, &[Item::new("bread").count(16)])
//! }
//! # let _ = kit;
//! ```

use alloc::vec::Vec;

use crate::items::Item;

/// What a container block holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    /// Its number of slots. It is 54 for a double chest.
    pub size: u8,
    /// The slots that hold something, 0 first.
    pub slots: Vec<(u8, Item)>,
}

/// Items packed one after another, as the host takes a list of them.
#[cfg(orewyn_worlds)]
pub(crate) fn packed_from(items: &[Item]) -> Result<Vec<u8>, crate::error::Error> {
    let mut out = Vec::new();
    for item in items {
        crate::items::pack(&mut out, 0, Some(item))?;
    }
    Ok(out)
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::Container;
    use crate::chunks::BlockPos;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::items::{Item, pack, unpack};
    use crate::world::host::inventory::{read, write};

    fn packed<'a>(
        slots: impl IntoIterator<Item = (u8, Option<&'a Item>)>,
    ) -> Result<Vec<u8>, Error> {
        let mut out = Vec::new();
        for (slot, item) in slots {
            pack(&mut out, slot, item)?;
        }
        Ok(out)
    }

    impl Ctx {
        /// The slots 5 to 45 of a player that hold something ([`slot`](crate::items::slot)).
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn inventory(&mut self, player: PlayerHandle) -> Result<Vec<(u8, Item)>, Error> {
            unpack(&read::player(player.to_wit())?)
        }

        /// The hotbar slot that a player holds, 0 to 8.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn held_slot(&mut self, player: PlayerHandle) -> Result<u8, Error> {
            Ok(read::selected(player.to_wit())?)
        }

        /// What the container at a block holds.
        ///
        /// # Errors
        ///
        /// When the chunk is not loaded or the block holds no items.
        pub fn container(&mut self, world: WorldHandle, at: BlockPos) -> Result<Container, Error> {
            let bytes = read::container(world.to_wit(), at.x, at.y, at.z)?;
            let (&size, items) = bytes
                .split_first()
                .ok_or_else(|| Error::new("the instance sent no container"))?;
            Ok(Container {
                size,
                slots: unpack(items)?,
            })
        }

        /// Puts an item in a slot of a player, or empties it with `None`.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the item does not exist or the count passes its limit.
        pub fn set_slot(
            &mut self,
            player: PlayerHandle,
            slot: u8,
            item: Option<&Item>,
        ) -> Result<(), Error> {
            let bytes = packed([(slot, item)])?;
            Ok(write::set(player.to_wit(), &bytes)?)
        }

        /// Puts items where a player has room, the hotbar first. What does not fit drops
        /// at the player's feet.
        ///
        /// # Errors
        ///
        /// As for [`Ctx::set_slot`].
        pub fn give_items(&mut self, player: PlayerHandle, items: &[Item]) -> Result<(), Error> {
            let bytes = packed(items.iter().map(|i| (0, Some(i))))?;
            Ok(write::give(player.to_wit(), &bytes)?)
        }

        /// Takes up to `count` of the item `id` from anywhere in the inventory and the
        /// cursor.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the item does not exist.
        pub fn take_items(
            &mut self,
            player: PlayerHandle,
            id: &str,
            count: u32,
        ) -> Result<(), Error> {
            Ok(write::take(player.to_wit(), id, count)?)
        }

        /// Empties a player's inventory, cursor and crafting grid.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn clear_inventory(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::clear(player.to_wit())?)
        }

        /// Makes a player hold the hotbar slot 0 to 8.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the slot is over 8.
        pub fn select_slot(&mut self, player: PlayerHandle, slot: u8) -> Result<(), Error> {
            Ok(write::select(player.to_wit(), slot)?)
        }

        /// Sets slots of the container at a block, 0 first. `None` empties a slot.
        ///
        /// # Errors
        ///
        /// When the world handle is stale, or an item does not exist or passes its limit.
        pub fn set_container(
            &mut self,
            world: WorldHandle,
            at: BlockPos,
            slots: &[(u8, Option<Item>)],
        ) -> Result<(), Error> {
            let bytes = packed(slots.iter().map(|(s, i)| (*s, i.as_ref())))?;
            Ok(write::set_container(
                world.to_wit(),
                at.x,
                at.y,
                at.z,
                &bytes,
            )?)
        }

        /// Empties the container at a block.
        ///
        /// # Errors
        ///
        /// When the world handle is stale.
        pub fn clear_container(&mut self, world: WorldHandle, at: BlockPos) -> Result<(), Error> {
            Ok(write::clear_container(world.to_wit(), at.x, at.y, at.z)?)
        }
    }
}
