//! Why a block changes.

use crate::world::host::blocks::level as host;

/// Why a block changes: the `orewyn:block/*` event that [`Level::change`](super::level::Level::change) raises.
// closed: the causes are those of the WIT `cause` of `host:blocks/level`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Cause {
    /// `orewyn:block/grow`.
    Grow,
    /// `orewyn:block/spread`.
    Spread,
    /// `orewyn:block/burn`: TNT that burns is primed.
    Burn,
    /// `orewyn:block/ignite`.
    Ignite,
    /// `orewyn:block/fade`.
    Fade,
    /// `orewyn:block/form`.
    Form,
    /// `orewyn:block/decay`: the blocks go with their drops, whatever state is given.
    Decay,
}

impl Cause {
    pub(super) const fn to_wit(self) -> host::Cause {
        match self {
            Self::Grow => host::Cause::Grow,
            Self::Spread => host::Cause::Spread,
            Self::Burn => host::Cause::Burn,
            Self::Ignite => host::Cause::Ignite,
            Self::Fade => host::Cause::Fade,
            Self::Form => host::Cause::Form,
            Self::Decay => host::Cause::Decay,
        }
    }
}
