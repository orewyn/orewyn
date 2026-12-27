//! A status effect as a plugin names it.

use alloc::string::String;

/// A status effect.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatusEffect {
    /// Its name without `minecraft:`, such as `speed`.
    pub name: String,
    /// The level minus one.
    pub amplifier: u8,
    /// Ticks left, or -1 for one that never ends.
    pub duration: i32,
}
