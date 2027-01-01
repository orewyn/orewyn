//! What players carry and what containers hold (`host:inventory`). Reads answer as of the
//! start of this tick. Changes apply after this tick's calls, in the order asked.
//!
//! Every slot that vanilla's `/item` names, of any entity, is read with
//! [`Ctx::fetch_item_slots`](crate::ctx::Ctx) and set with
//! [`Ctx::set_item_slot`](crate::ctx::Ctx).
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

mod slots;

use alloc::vec::Vec;

use crate::items::Item;

pub use slots::ItemSlots;
pub(crate) use slots::{SLOTS_SENDER, slots_reply};

/// What a container block holds.
#[derive(Debug, Clone, PartialEq)]
pub struct Container {
    /// Its number of slots. It is 54 for a double chest.
    pub size: u8,
    /// The slots that hold something, 0 first.
    pub slots: Vec<(u8, Item)>,
}

impl Container {
    /// Reads the answer of the host: the number of slots, then the slots that hold something.
    #[cfg(orewyn_worlds)]
    pub(crate) fn unpack(bytes: &[u8]) -> Result<Self, crate::error::Error> {
        let (&size, items) = bytes
            .split_first()
            .ok_or_else(|| crate::error::Error::new("the instance sent no container"))?;
        Ok(Self {
            size,
            slots: crate::items::unpack(items)?,
        })
    }
}

/// Items packed one after another, as the host takes a list of them.
#[cfg(orewyn_worlds)]
pub(crate) fn packed_from(items: &[Item]) -> Result<Vec<u8>, crate::error::Error> {
    crate::items::packed(items.iter().map(|item| (0, Some(item))))
}

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use super::{Container, packed_from};
    use crate::chunks::BlockPos;
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::{PlayerHandle, WorldHandle};
    use crate::items::{Item, packed, unpack};
    use crate::world::host::inventory::{read, write};

    impl Ctx {
        /// The slots 5 to 45 of a player that hold something ([`slot`](crate::items::slot)).
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn inventory(&self, player: PlayerHandle) -> Result<Vec<(u8, Item)>, Error> {
            unpack(&read::player(player.to_wit())?)
        }

        /// The hotbar slot that a player holds, 0 to 8.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn held_slot(&self, player: PlayerHandle) -> Result<u8, Error> {
            Ok(read::selected(player.to_wit())?)
        }

        /// What the container at a block holds. A composter has one slot, which holds bone
        /// meal when the composter is ready.
        ///
        /// # Errors
        ///
        /// When the chunk is not loaded or the block holds no items.
        pub fn container(&self, world: WorldHandle, at: BlockPos) -> Result<Container, Error> {
            let bytes = read::container(world.to_wit(), at.x, at.y, at.z)?;
            Container::unpack(&bytes)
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
            let bytes = packed_from(items)?;
            Ok(write::give(player.to_wit(), &bytes)?)
        }

        /// As [`Ctx::give_items`], but what does not fit belongs to the player: nobody else
        /// picks it up, and the player can at once, as with vanilla's `/give`.
        ///
        /// # Errors
        ///
        /// As for [`Ctx::set_slot`].
        pub fn give_items_owned(
            &mut self,
            player: PlayerHandle,
            items: &[Item],
        ) -> Result<(), Error> {
            let bytes = packed_from(items)?;
            Ok(write::give_owned(player.to_wit(), &bytes)?)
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

        /// Sets slots of the container at a block, 0 first. `None` empties a slot. One item
        /// in the slot of a composter is composted.
        ///
        /// # Errors
        ///
        /// When the world handle is stale, an item does not exist or passes its limit, or
        /// the block cannot hold the stack.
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
