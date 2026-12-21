//! Showing a player things that are not chat (`host:display/write`):
//! styled system messages, the action bar and titles. Each call applies
//! after this tick's calls.
//!
//! ```
//! use loam::prelude::*;
//!
//! fn welcome(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let title = text!("Welcome").color("gold");
//!     ctx.title(player, &title, &Text::plain("to the lobby"), [10, 60, 10])?;
//!     ctx.action_bar(player, &text!("{} online", 3))
//! }
//! # let _ = welcome;
//! ```

#[cfg(loam_worlds)]
mod calls {
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::text::Text;
    use crate::world::host::display::write;

    impl Ctx {
        /// A system message with colours and styles.
        ///
        /// # Errors
        ///
        /// When the handle is stale or the permission is missing.
        pub fn tell_styled(&mut self, player: PlayerHandle, text: &Text) -> Result<(), Error> {
            Ok(write::message(player.to_wit(), &text.to_wire())?)
        }

        /// Text above the hotbar.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn action_bar(&mut self, player: PlayerHandle, text: &Text) -> Result<(), Error> {
            Ok(write::action_bar(player.to_wit(), &text.to_wire())?)
        }

        /// A title and a subtitle. `times` is fade in, stay and fade out, in ticks.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn title(
            &mut self,
            player: PlayerHandle,
            title: &Text,
            subtitle: &Text,
            [fade_in, stay, fade_out]: [u32; 3],
        ) -> Result<(), Error> {
            Ok(write::title(
                player.to_wit(),
                &title.to_wire(),
                &subtitle.to_wire(),
                fade_in,
                stay,
                fade_out,
            )?)
        }

        /// Takes the title off the screen.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn clear_title(&mut self, player: PlayerHandle) -> Result<(), Error> {
            Ok(write::clear_title(player.to_wit())?)
        }
    }
}
