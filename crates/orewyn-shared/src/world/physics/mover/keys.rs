//! The keys that a player holds down.

/// The keys that steer a player in one tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[expect(clippy::struct_excessive_bools, reason = "independent keys")]
pub struct Keys {
    /// Walk ahead.
    pub forward: bool,
    /// Walk back.
    pub back: bool,
    /// Walk to the left.
    pub left: bool,
    /// Walk to the right.
    pub right: bool,
    /// Jump, swim up, or rise in flight.
    pub jump: bool,
    /// Sneak, swim down, or sink in flight.
    pub sneak: bool,
    /// Sprint.
    pub sprint: bool,
    /// Use the item in the hand, which slows the player.
    pub use_item: bool,
}
