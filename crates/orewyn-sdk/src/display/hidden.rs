//! Who sees whom (`host:display/write`): a hidden player leaves the viewer's world, and
//! its locator bar, until the plugin shows it again. NPCs and entities are hidden with
//! [`Ctx::hide_npc`](crate::ctx::Ctx) and [`Ctx::hide_entity`](crate::ctx::Ctx).

#[cfg(orewyn_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::world::host::display::write;

    impl Ctx {
        /// Hides `player` from `viewer`, also across reconnects, until this plugin shows
        /// it again or stops. With `unlist` the viewer's tab list loses it too. Needs
        /// `host:display/write`.
        ///
        /// ```
        /// use orewyn::prelude::*;
        ///
        /// fn vanish(ctx: &mut Ctx, admin: PlayerHandle) -> Result<(), Error> {
        ///     ctx.hide_player_from_all(admin, true)
        /// }
        /// # let _ = vanish;
        /// ```
        ///
        /// # Errors
        ///
        /// When a handle is stale, or both are the same player.
        pub fn hide_player(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
            unlist: bool,
        ) -> Result<(), Error> {
            Ok(write::hide_player(
                viewer.to_wit(),
                player.to_wit(),
                unlist,
            )?)
        }

        /// Shows `player` to `viewer` again, also one hidden from everyone.
        ///
        /// # Errors
        ///
        /// When a handle is stale, or both are the same player.
        pub fn show_player(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
        ) -> Result<(), Error> {
            Ok(write::show_player(viewer.to_wit(), player.to_wit())?)
        }

        /// Hides `player` from everyone, also those who join later.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn hide_player_from_all(
            &mut self,
            player: PlayerHandle,
            unlist: bool,
        ) -> Result<(), Error> {
            Ok(write::hide_player_from_all(player.to_wit(), unlist)?)
        }

        /// Takes away all that this plugin hid of `player`.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn show_player_to_all(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::show_player_to_all(player.to_wit())?)
        }
    }
}
