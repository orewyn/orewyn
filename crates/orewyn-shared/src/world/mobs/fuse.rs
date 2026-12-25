//! The fuse of a mob that explodes.

/// A change of the fuse of a mob that explodes, as `Creeper` of 26.4.1.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fuse {
    /// It starts to swell and hisses.
    Swells,
    /// It calms down.
    Shrinks,
    /// It explodes now.
    Explodes,
}
