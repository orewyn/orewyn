//! What status effects change in how a body moves.

/// The status effects that change how a body moves. A level is the amplifier plus one,
/// and 0 when the effect is not active.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct MoveEffects {
    /// Speed.
    pub speed: u16,
    /// Slowness.
    pub slowness: u16,
    /// Jump boost.
    pub jump_boost: u16,
    /// Levitation.
    pub levitation: u16,
    /// Slow falling.
    pub slow_falling: bool,
    /// Dolphin's grace.
    pub dolphins_grace: bool,
    /// Weaving, which eases cobwebs.
    pub weaving: bool,
}
