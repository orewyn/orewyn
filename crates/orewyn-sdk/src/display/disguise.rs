//! Players who look like another entity to chosen viewers (`host:display/write`).

#[cfg(orewyn_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::npcs::NpcForm;
    use crate::world::host::display::write as display;

    impl Ctx {
        /// Lets `viewer` see `player` as the entity of `form`, such as a cow or a falling
        /// block. The disguise moves, turns, sneaks and swings with the player. What the
        /// viewer hits or uses is the player. Its own client, health, hitbox and reach stay
        /// as they are. The disguise lasts until this plugin ends it or stops, or the player
        /// leaves. Needs `host:display/write`.
        ///
        /// ```
        /// use orewyn::npcs::NpcForm;
        /// use orewyn::prelude::*;
        ///
        /// fn hide_as_cow(ctx: &mut Ctx, hider: PlayerHandle) -> Result<(), Error> {
        ///     ctx.disguise_player_for_all(hider, &NpcForm::new("cow"))
        /// }
        /// # let _ = hide_as_cow;
        /// ```
        ///
        /// # Errors
        ///
        /// When a handle is stale or the permission is missing. Also when the viewer is the
        /// player. Also when the kind is unknown, is an ender dragon or lacks a value.
        pub fn disguise_player(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
            form: &NpcForm,
        ) -> Result<(), Error> {
            let data = form.to_bytes()?;
            Ok(display::disguise_player(
                viewer.to_wit(),
                player.to_wit(),
                &form.kind,
                &data,
            )?)
        }

        /// Ends the disguise of `player` for `viewer`, also one given to everyone.
        ///
        /// # Errors
        ///
        /// When a handle is stale, the permission is missing, or the viewer is the player.
        pub fn clear_player_disguise(
            &mut self,
            viewer: PlayerHandle,
            player: PlayerHandle,
        ) -> Result<(), Error> {
            Ok(display::clear_player_disguise(
                viewer.to_wit(),
                player.to_wit(),
            )?)
        }

        /// [`Self::disguise_player`] for everyone, also those who join later.
        ///
        /// # Errors
        ///
        /// As [`Self::disguise_player`].
        pub fn disguise_player_for_all(
            &mut self,
            player: PlayerHandle,
            form: &NpcForm,
        ) -> Result<(), Error> {
            let data = form.to_bytes()?;
            Ok(display::disguise_player_for_all(
                player.to_wit(),
                &form.kind,
                &data,
            )?)
        }

        /// Ends all disguises that this plugin gave `player`.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn clear_player_disguise_for_all(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(display::clear_player_disguise_for_all(player.to_wit())?)
        }
    }
}
