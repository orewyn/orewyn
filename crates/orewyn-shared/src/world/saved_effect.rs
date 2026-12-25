//! A status effect as a saved entity keeps it.

use alloc::boxed::Box;
use alloc::string::String;

/// An active effect of a saved mob, as vanilla's `active_effects`.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct SavedEffect {
    /// Its name, without `minecraft:`.
    pub effect: String,
    /// The level minus one.
    pub amplifier: u8,
    /// Ticks left, or -1 for one that never ends.
    pub duration: i32,
    /// From a beacon or conduit.
    pub ambient: bool,
    /// Whether it shows particles.
    pub particles: bool,
    /// Whether it shows an icon.
    pub icon: bool,
    /// A weaker, longer effect that returns when this one ends.
    pub hidden: Option<Box<SavedEffect>>,
}
