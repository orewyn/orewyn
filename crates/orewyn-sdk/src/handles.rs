//! Host handles. The host issues them and checks them on every call. A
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

    /// The handle as the host reads it in a list: the slot, then the generation.
    #[cfg(orewyn_worlds)]
    pub(crate) fn to_bytes(self) -> [u8; 8] {
        let word = u64::from(self.slot) | u64::from(self.generation) << 32;
        word.to_le_bytes()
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
/// `players` as the host reads them, 8 bytes each.
#[cfg(orewyn_worlds)]
pub(crate) fn pack_players(players: &[PlayerHandle]) -> alloc::vec::Vec<u8> {
    players.iter().flat_map(|p| p.to_bytes()).collect()
}

pub(crate) fn players_in(bytes: &[u8]) -> impl Iterator<Item = PlayerHandle> {
    bytes.as_chunks::<8>().0.iter().map(|c| {
        let word = |b: &[u8]| b.try_into().map_or(0, u32::from_le_bytes);
        PlayerHandle::new(word(&c[..4]), word(&c[4..]))
    })
}
