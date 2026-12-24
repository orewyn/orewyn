//! The values that cross a contract call when the caller and the provider
//! do not share a Rust trait: a WebAssembly caller or provider.

/// A host handle: an opaque token that the host issues and checks. It is
/// not an entity ID, so a plugin cannot forge a reference to another entity.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Handle {
    /// The slot in the host's handle table.
    pub slot: u32,
    /// Changes each time the slot is reused, so an old handle goes stale.
    pub generation: u32,
}

impl Handle {
    /// The handle as it travels in a column of handles: slot, then
    /// generation, each four bytes little-endian.
    #[must_use]
    pub fn to_bytes(self) -> [u8; 8] {
        let mut out = [0u8; 8];
        out[..4].copy_from_slice(&self.slot.to_le_bytes());
        out[4..].copy_from_slice(&self.generation.to_le_bytes());
        out
    }

    /// Reads a handle from its eight bytes.
    #[must_use]
    pub fn from_bytes(bytes: [u8; 8]) -> Self {
        let (slot, generation) = bytes.split_at(4);
        let word = |b: &[u8]| b.try_into().map_or(0, u32::from_le_bytes);
        Self {
            slot: word(slot),
            generation: word(generation),
        }
    }
}

/// One argument or result of a dynamic call.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Value {
    /// No value (`result<_, string>`).
    Unit,
    /// A boolean.
    Bool(bool),
    /// An unsigned 8 bit integer.
    U8(u8),
    /// An unsigned 16 bit integer.
    U16(u16),
    /// An unsigned 32 bit integer.
    U32(u32),
    /// An unsigned 64 bit integer.
    U64(u64),
    /// A signed 32 bit integer.
    S32(i32),
    /// A signed 64 bit integer.
    S64(i64),
    /// A string.
    Str(String),
    /// A list of bytes.
    Bytes(Vec<u8>),
    /// A host handle.
    Handle(Handle),
}

/// Checks handles. The kernel's handle table implements it.
pub trait HandleCheck: Send + Sync {
    /// Whether the handle is live: issued by the host and not stale.
    fn is_valid(&self, handle: Handle) -> bool;
}
