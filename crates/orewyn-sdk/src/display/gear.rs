//! Other items on a player for chosen viewers (`host:display/write`).

#[cfg(orewyn_worlds)]
mod calls {
    use alloc::vec::Vec;

    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::items::{EquipmentSlot, Item, packed};
    use crate::world::host::display::write;

    fn pack(slots: &[(EquipmentSlot, Option<Item>)]) -> Result<Vec<u8>, Error> {
        packed(
            slots
                .iter()
                .map(|(slot, item)| (*slot as u8, item.as_ref())),
        )
    }

    impl Ctx {
        /// Shows `viewer` other items on `player` than it has, such as team armour.
        /// `None` shows a slot empty. A slot without an entry keeps what this plugin said
        /// of it before. The inventory, the armour value and what the player itself sees
        /// stay. It lasts, also across reconnects, until this plugin clears it or stops.
        ///
        /// Among plugins the last call for a slot wins. Needs `host:display/write`.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn disguise(ctx: &mut Ctx, enemy: PlayerHandle, player: PlayerHandle) -> Result<(), Error> {
        ///     let worn = [
        ///         (EquipmentSlot::Head, Some(Item::new("red_wool"))),
        ///         (EquipmentSlot::Chest, None),
        ///     ];
        ///     ctx.show_player_gear(enemy, player, &worn)
        /// }
        /// # let _ = disguise;
        /// ```
        ///
        /// # Errors
        ///
        /// When a handle is stale or both are the same player. When an item does not read,
        /// or a slot is given twice or is one that a player has not. When the permission
        /// is missing.
        pub fn show_player_gear(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
            slots: &[(EquipmentSlot, Option<Item>)],
        ) -> Result<(), Error> {
            let items = pack(slots)?;
            Ok(write::show_player_gear(
                viewer.to_wit(),
                player.to_wit(),
                &items,
            )?)
        }

        /// The same for everyone, also those who join later.
        ///
        /// # Errors
        ///
        /// As [`Self::show_player_gear`].
        pub fn show_player_gear_for_all(
            &mut self,
            player: PlayerHandle,
            slots: &[(EquipmentSlot, Option<Item>)],
        ) -> Result<(), Error> {
            let items = pack(slots)?;
            Ok(write::show_player_gear_for_all(player.to_wit(), &items)?)
        }

        /// Shows `viewer` the own items of `player` again, also where this plugin showed
        /// others to everyone.
        ///
        /// # Errors
        ///
        /// When a handle is stale, both are the same player or the permission is missing.
        pub fn clear_player_gear(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
        ) -> Result<(), Error> {
            Ok(write::clear_player_gear(viewer.to_wit(), player.to_wit())?)
        }

        /// Takes away all that this plugin showed on `player`.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn clear_player_gear_for_all(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::clear_player_gear_for_all(player.to_wit())?)
        }
    }
}
