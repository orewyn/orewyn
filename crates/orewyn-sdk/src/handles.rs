//! Host handles. The host issues them and checks them on every call; a
//! plugin cannot make one up, and one goes stale when its player leaves or
//! its world unloads.
//!
//! ```
//! use orewyn::prelude::*;
//!
//! // A handle is only ever received, never built:
//! fn first(handles: &[PlayerHandle]) -> Option<PlayerHandle> {
//!     handles.first().copied()
//! }
//! # let _ = first;
//! ```

use crate::world::host::types::handles as wit;

/// A player. See the [module](self) for the rules of handles.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PlayerHandle {
    slot: u32,
    generation: u32,
}

/// A world.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct WorldHandle {
    slot: u32,
    generation: u32,
}

impl PlayerHandle {
    pub(crate) const fn new(slot: u32, generation: u32) -> Self {
        Self { slot, generation }
    }

    #[doc(hidden)]
    #[must_use]
    pub const fn to_wit(self) -> wit::PlayerHandle {
        wit::PlayerHandle {
            slot: self.slot,
            generation: self.generation,
        }
    }

    pub(crate) const fn from_wit(h: wit::PlayerHandle) -> Self {
        Self::new(h.slot, h.generation)
    }
}

impl WorldHandle {
    #[doc(hidden)]
    #[must_use]
    pub const fn to_wit(self) -> wit::WorldHandle {
        wit::WorldHandle {
            slot: self.slot,
            generation: self.generation,
        }
    }

    #[cfg(orewyn_worlds)]
    pub(crate) const fn from_wit(h: wit::WorldHandle) -> Self {
        Self {
            slot: h.slot,
            generation: h.generation,
        }
    }
}

/// The player handles in `bytes`, 8 little-endian bytes each.
pub(crate) fn players_in(bytes: &[u8]) -> impl Iterator<Item = PlayerHandle> {
    bytes.as_chunks::<8>().0.iter().map(|c| {
        let word = |b: &[u8]| b.try_into().map_or(0, u32::from_le_bytes);
        PlayerHandle::new(word(&c[..4]), word(&c[4..]))
    })
}
