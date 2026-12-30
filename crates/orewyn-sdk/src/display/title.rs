//! Titles, whole or part by part, as `/title` sends them.

use crate::ctx::Ctx;
use crate::error::Error;
use crate::handles::PlayerHandle;
use crate::text::Text;
use crate::world::host::display::write;

impl Ctx {
    /// A title and a subtitle. `times` is fade in, stay and fade out, in ticks.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn title(
        &mut self,
        player: PlayerHandle,
        title: impl Into<Text>,
        subtitle: impl Into<Text>,
        [fade_in, stay, fade_out]: [u32; 3],
    ) -> Result<(), Error> {
        Ok(write::title(
            player.to_wit(),
            &title.into().to_wire(),
            &subtitle.into().to_wire(),
            fade_in,
            stay,
            fade_out,
        )?)
    }

    /// Shows `title` alone, with the subtitle and the times that the player has.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn set_title(&mut self, player: PlayerHandle, title: impl Into<Text>) -> Result<(), Error> {
        Ok(write::set_title(player.to_wit(), &title.into().to_wire())?)
    }

    /// Sets the subtitle of the title that shows next.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn set_subtitle(
        &mut self,
        player: PlayerHandle,
        subtitle: impl Into<Text>,
    ) -> Result<(), Error> {
        Ok(write::set_subtitle(
            player.to_wit(),
            &subtitle.into().to_wire(),
        )?)
    }

    /// Sets the times of the player's titles. `times` is fade in, stay and fade out, in
    /// ticks.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn set_title_times(&mut self, player: PlayerHandle, times: [u32; 3]) -> Result<(), Error> {
        let [fade_in, stay, fade_out] = times;
        Ok(write::title_times(
            player.to_wit(),
            fade_in,
            stay,
            fade_out,
        )?)
    }

    /// Takes the title off the screen and keeps the times, as `/title clear` does.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn hide_title(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(write::hide_title(player.to_wit())?)
    }

    /// Takes the title off the screen and sets the times back, as `/title reset` does.
    ///
    /// # Errors
    ///
    /// When the handle is stale.
    pub fn clear_title(&mut self, player: PlayerHandle) -> Result<(), Error> {
        Ok(write::clear_title(player.to_wit())?)
    }
}
