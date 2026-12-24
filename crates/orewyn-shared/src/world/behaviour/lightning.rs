//! What a lightning bolt asks of the blocks around it.

/// A part of a strike.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lightning {
    /// The bolt struck the block at the position.
    Struck,
    /// The bolt lights fire at the position, and tries so many places beside it.
    Fire(u32),
}
