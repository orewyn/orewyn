//! What a state is like, as the engine asks.

use orewyn_shared::world::behaviour::Pushing;

/// What the engine needs to know of a state besides its properties.
#[derive(Debug, Clone, Copy, Default)]
pub struct Shape {
    /// Carries power through itself (`isRedstoneConductor`).
    pub conductor: bool,
    /// Bit `6 * support + face`: faces as [`Direction::ALL`], supports full, rigid, centre.
    pub sturdy: u32,
    /// How a piston meets it.
    pub pushing: Pushing,
    /// Vanilla's ordinal of the instrument that a note block takes from it.
    pub instrument: u8,
}
