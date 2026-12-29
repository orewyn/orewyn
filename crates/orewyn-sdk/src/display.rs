//! Showing a player things that are not chat (`host:display/write`). These are
//! styled system messages, the action bar, titles, boss bars, particles,
//! the tab list ([`TabEntry`]) and blocks that are not there. [`board`] has the sidebar and
//! teams. Each call applies after this tick's calls.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn welcome(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let title = text!("Welcome").color("gold");
//!     ctx.title(player, &title, &Text::plain("to the lobby"), [10, 60, 10])?;
//!     ctx.action_bar(player, &text!("{} online", 3))
//! }
//! # let _ = welcome;
//! ```

pub mod board;
mod environment;
mod fakes;
mod hidden;
mod links;
mod outline;
mod particles;
mod sound;
mod tab;

pub use board::{Team, Who};
pub use environment::Weather;
pub use fakes::{DyeColor, SignSide};
pub use sound::{Sound, SoundCategory};
pub use tab::TabEntry;

/// The colour of a boss bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[non_exhaustive]
pub enum BarColor {
    /// Pink.
    Pink,
    /// Blue.
    Blue,
    /// Red.
    Red,
    /// Green.
    Green,
    /// Yellow.
    Yellow,
    /// Purple.
    Purple,
    /// White.
    White,
}

impl BarColor {
    /// The name the host takes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Pink => "pink",
            Self::Blue => "blue",
            Self::Red => "red",
            Self::Green => "green",
            Self::Yellow => "yellow",
            Self::Purple => "purple",
            Self::White => "white",
        }
    }
}

#[cfg(orewyn_worlds)]
mod calls {

    use super::BarColor;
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

        /// Answers a command of standard input or RCON, with the number of
        /// [`crate::events::PlayerCommand::console`].
        ///
        /// # Errors
        ///
        /// When the plugin has no grant.
        pub fn answer_console(&mut self, console: u32, text: &Text) -> Result<(), Error> {
            Ok(write::answer_console(console, &text.to_wire())?)
        }

        /// Gives a command its result, with the number of
        /// [`crate::events::PlayerCommand::console`]. 0 means that it failed. A command
        /// method does this through [`crate::cmd::Command::set_result`].
        ///
        /// # Errors
        ///
        /// When the plugin has no grant.
        pub fn command_result(&mut self, console: u32, value: i32) -> Result<(), Error> {
            Ok(write::command_result(console, value)?)
        }

        /// Completes what a player types, for [`crate::events::PlayerCommandSuggest`].
        /// `#[orewyn::suggests]` calls this with what its method returns.
        ///
        /// # Errors
        ///
        /// When the plugin has no grant.
        pub fn suggest<W: AsRef<str>>(&mut self, ticket: u32, words: &[W]) -> Result<(), Error> {
            let words: alloc::vec::Vec<&str> = words.iter().map(AsRef::as_ref).collect();
            Ok(write::suggest(ticket, &words.join("\n"))?)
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

        /// Shows a boss bar, or changes the one with this number. Each plugin
        /// numbers its own bars. `progress` is from 0 to 1. `notches` is 0, 6,
        /// 10, 12 or 20.
        ///
        /// # Errors
        ///
        /// When the handle is stale or `notches` is not one of those.
        pub fn boss_bar(
            &mut self,
            player: PlayerHandle,
            bar: u32,
            name: &Text,
            progress: f32,
            color: BarColor,
            notches: u8,
        ) -> Result<(), Error> {
            #[allow(
                clippy::cast_possible_truncation,
                clippy::cast_sign_loss,
                reason = "clamped to 0..=1000 first"
            )]
            let thousandths = (progress.clamp(0.0, 1.0) * 1000.0) as u32;
            let (to, wire) = (player.to_wit(), name.to_wire());
            Ok(write::boss_bar(
                to,
                bar,
                &wire,
                thousandths,
                color.name(),
                notches,
            )?)
        }

        /// Takes a boss bar of this plugin away.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn remove_boss_bar(&mut self, player: PlayerHandle, bar: u32) -> Result<(), Error> {
            Ok(write::remove_boss_bar(player.to_wit(), bar)?)
        }

        /// Shows `title` alone, with the subtitle and the times that the player has.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn set_title(&mut self, player: PlayerHandle, title: &Text) -> Result<(), Error> {
            Ok(write::set_title(player.to_wit(), &title.to_wire())?)
        }

        /// Sets the subtitle of the title that shows next.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn set_subtitle(&mut self, player: PlayerHandle, subtitle: &Text) -> Result<(), Error> {
            Ok(write::set_subtitle(player.to_wit(), &subtitle.to_wire())?)
        }

        /// Sets the times of the player's titles. `times` is fade in, stay and fade out, in
        /// ticks.
        ///
        /// # Errors
        ///
        /// When the handle is stale.
        pub fn set_title_times(
            &mut self,
            player: PlayerHandle,
            times: [u32; 3],
        ) -> Result<(), Error> {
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
}
