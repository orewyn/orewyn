//! Showing a player things that are not chat (`host:display/write`):
//! styled system messages, the action bar, titles, boss bars, particles,
//! and in [`board`] the sidebar and teams. Each call applies after this tick's calls.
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
mod particles;
mod sound;

pub use board::Team;
pub use sound::{Sound, SoundCategory};

/// The colour of a boss bar.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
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
    use alloc::format;

    use super::sound::thousandths;
    use super::{BarColor, Sound, SoundCategory, particles};
    use crate::ctx::Ctx;
    use crate::error::Error;
    use crate::handles::PlayerHandle;
    use crate::satchel::fx::Frame;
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

        /// Shows a boss bar, or changes the one with this number; each plugin
        /// numbers its own bars. `progress` is from 0 to 1; `notches` is 0, 6,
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

        /// Shows `count` particles to this player, at most 1000: a vanilla
        /// particle that takes no options, such as `flame` or `heart`, spread
        /// around `at` by `spread` blocks on each axis.
        ///
        /// # Errors
        ///
        /// When the handle is stale, a value is not finite or `count` is too high.
        pub fn particle(
            &mut self,
            player: PlayerHandle,
            particle: &str,
            [x, y, z]: [f64; 3],
            [dx, dy, dz]: [f64; 3],
            count: u32,
        ) -> Result<(), Error> {
            let at = format!("{x} {y} {z} {dx} {dy} {dz}");
            Ok(write::particle(player.to_wit(), particle, &at, count)?)
        }

        /// Shows a [`Frame`](crate::satchel::fx::Frame) of particles to this
        /// player: colours, options and velocities, in as few calls as fit.
        ///
        /// # Errors
        ///
        /// When the handle is stale, or a block state does not exist.
        pub fn show(&mut self, player: PlayerHandle, frame: &Frame) -> Result<(), Error> {
            for batch in particles::calls(frame) {
                write::particles(player.to_wit(), &batch)?;
            }
            Ok(())
        }

        /// Plays `sound` to this player from the place `at`. At most 32 sounds
        /// are played or stopped for one player in one tick.
        ///
        /// # Errors
        ///
        /// When the handle is stale, the name is not a sound name of at most 256
        /// bytes, the volume or pitch is too high, or the tick's limit is used up.
        pub fn play_sound(
            &mut self,
            player: PlayerHandle,
            sound: &Sound,
            [x, y, z]: [f64; 3],
        ) -> Result<(), Error> {
            Ok(write::sound(
                player.to_wit(),
                &sound.name,
                sound.category.name(),
                &format!("{x} {y} {z}"),
                thousandths(sound.volume),
                thousandths(sound.pitch),
                sound.seed,
            )?)
        }

        /// Plays `sound` to this player from `source`, a player whom it follows.
        ///
        /// # Errors
        ///
        /// As for [`Ctx::play_sound`].
        pub fn play_sound_from(
            &mut self,
            player: PlayerHandle,
            source: PlayerHandle,
            sound: &Sound,
        ) -> Result<(), Error> {
            Ok(write::player_sound(
                player.to_wit(),
                source.to_wit(),
                &sound.name,
                sound.category.name(),
                thousandths(sound.volume),
                thousandths(sound.pitch),
                sound.seed,
            )?)
        }

        /// Plays `sound` to this player from this plugin's NPC with number `npc`
        /// in the player's world. Plays nothing when the player sees no such NPC.
        ///
        /// # Errors
        ///
        /// As for [`Ctx::play_sound`].
        pub fn play_sound_from_npc(
            &mut self,
            player: PlayerHandle,
            npc: u32,
            sound: &Sound,
        ) -> Result<(), Error> {
            Ok(write::npc_sound(
                player.to_wit(),
                npc,
                &sound.name,
                sound.category.name(),
                thousandths(sound.volume),
                thousandths(sound.pitch),
                sound.seed,
            )?)
        }

        /// Stops this player's sounds with this name and category; `None` means
        /// every one.
        ///
        /// # Errors
        ///
        /// As for [`Ctx::play_sound`].
        pub fn stop_sound(
            &mut self,
            player: PlayerHandle,
            name: Option<&str>,
            category: Option<SoundCategory>,
        ) -> Result<(), Error> {
            Ok(write::stop_sound(
                player.to_wit(),
                name.unwrap_or_default(),
                category.map_or("", SoundCategory::name),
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
