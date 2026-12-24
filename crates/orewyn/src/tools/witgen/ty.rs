//! The WIT types that contracts of 0.0.2 can carry.

/// A WIT type that 0.0.2 contracts can carry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ty {
    /// No value.
    Unit,
    /// `bool`.
    Bool,
    /// `u8`.
    U8,
    /// `u16`.
    U16,
    /// `u32`.
    U32,
    /// `u64`.
    U64,
    /// `s32`.
    S32,
    /// `s64`.
    S64,
    /// `string`.
    Str,
    /// `list<u8>`.
    Bytes,
    /// A host handle.
    Handle,
}

impl Ty {
    /// The Rust type in the trait.
    pub fn rust(self) -> &'static str {
        match self {
            Self::Unit => "()",
            Self::Bool => "bool",
            Self::U8 => "u8",
            Self::U16 => "u16",
            Self::U32 => "u32",
            Self::U64 => "u64",
            Self::S32 => "i32",
            Self::S64 => "i64",
            Self::Str => "String",
            Self::Bytes => "Vec<u8>",
            Self::Handle => "Handle",
        }
    }
}
