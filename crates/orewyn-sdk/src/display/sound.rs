//! Sounds: of vanilla or of a resource pack, from a place, a player or an NPC.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn win(ctx: &mut Ctx, player: PlayerHandle) -> Result<(), Error> {
//!     let fanfare = Sound::new("ui.toast.challenge_complete").category(SoundCategory::Ui);
//!     ctx.play_sound(player, &fanfare, [0.5, 65.0, 0.5])
//! }
//! # let _ = win;
//! ```

use alloc::borrow::ToOwned;
use alloc::string::String;

/// The volume slider a sound is under, in the client's settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum SoundCategory {
    /// Master.
    #[default]
    Master,
    /// Music.
    Music,
    /// Jukeboxes and note blocks.
    Record,
    /// Weather.
    Weather,
    /// Blocks.
    Block,
    /// Hostile creatures.
    Hostile,
    /// Friendly creatures.
    Neutral,
    /// Players.
    Player,
    /// Ambient and environment.
    Ambient,
    /// Voice and speech.
    Voice,
    /// The interface.
    Ui,
}

impl SoundCategory {
    /// The name the host takes, as `/playsound` does.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Master => "master",
            Self::Music => "music",
            Self::Record => "record",
            Self::Weather => "weather",
            Self::Block => "block",
            Self::Hostile => "hostile",
            Self::Neutral => "neutral",
            Self::Player => "player",
            Self::Ambient => "ambient",
            Self::Voice => "voice",
            Self::Ui => "ui",
        }
    }
}

/// A sound to play: `namespace:path` of vanilla (`minecraft:` may be left
/// out) or of a resource pack. Volume and pitch are 1, the category is
/// [`SoundCategory::Master`] and the seed 0 until set.
#[derive(Debug, Clone, PartialEq)]
pub struct Sound {
    pub(crate) name: String,
    pub(crate) category: SoundCategory,
    pub(crate) volume: f32,
    pub(crate) pitch: f32,
    pub(crate) seed: i64,
}

impl Sound {
    /// The sound with this name.
    #[must_use]
    pub fn new(name: &str) -> Self {
        Self {
            name: name.to_owned(),
            category: SoundCategory::default(),
            volume: 1.0,
            pitch: 1.0,
            seed: 0,
        }
    }

    /// Under this volume slider.
    #[must_use]
    pub const fn category(mut self, category: SoundCategory) -> Self {
        self.category = category;
        self
    }

    /// From 0 to 1000; above 1 it also carries farther.
    #[must_use]
    pub const fn volume(mut self, volume: f32) -> Self {
        self.volume = volume;
        self
    }

    /// From 0 to 2.
    #[must_use]
    pub const fn pitch(mut self, pitch: f32) -> Self {
        self.pitch = pitch;
        self
    }

    /// Which of the sound's variants the client picks.
    #[must_use]
    pub const fn seed(mut self, seed: i64) -> Self {
        self.seed = seed;
        self
    }
}

/// A volume or pitch as the host takes it. A negative one or one that is no number
/// is 0, and the host refuses one that is too high.
#[cfg(orewyn_worlds)]
#[allow(
    clippy::cast_possible_truncation,
    clippy::cast_sign_loss,
    reason = "a cast saturates, and the host checks the range"
)]
pub(super) fn thousandths(v: f32) -> u32 {
    (v * 1000.0) as u32
}
