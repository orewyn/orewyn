//! Growth that something other than a tick or an item asks for, such as a plugin.

/// What to do to the block.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Growing {
    /// One dose of bone meal, with its chance to fail and its particles.
    BoneMeal,
    /// The whole tree of a sapling, propagule, azalea or mushroom at once.
    Tree,
}
