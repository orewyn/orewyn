//! Java Edition types, text components and generated packet codecs, on top of the
//! binary primitives and NBT of [`crate::wire`], which it re-exports.
//!
//! Everything here is pure: no I/O. [`Decode`] never panics and checks every
//! length against a limit before it allocates.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing, clippy::string_slice)]

// The paths inside are the same as when this was a module of `orewyn`.
use crate as protocol;
use orewyn_model::{version, wire};

mod generic;
mod packet;
mod text;
mod types;

#[cfg(feature = "proptest")]
pub mod arbitrary;
#[allow(
    unused_parens,
    clippy::double_parens,
    clippy::too_many_lines,
    clippy::match_same_arms,
    clippy::struct_excessive_bools,
    clippy::large_enum_variant,
    reason = "generated code follows the schema: one match arm per variant, vanilla field layouts and variant sizes, strategies nested in parentheses"
)]
pub mod generated;

pub use crate::version::{PROTOCOL_VERSION, VERSION_NAME};
pub use crate::wire::{
    Decode, DecodeError, DecodeErrorKind, DecodeResult, Encode, MixedListError, NBT_MAX_DEPTH, Nbt,
    NbtCompound, NbtList, OptionalNbt, VarInt, VarLong, decode_exact, encode_to_vec, read_len,
    read_str, read_varint, snbt, take, write_len, write_str, write_varint,
};
pub use generic::{
    Chained, Delimited, Either, IdOr, IdSet, LengthPrefixed, Masked, MaskedVec, Patch, TaggedUnion,
    Terminated,
};
pub use packet::{Direction, Packet, PacketInfo, State, marker};
pub use text::{JsonText, TextComponent};
pub use types::{
    Angle, BitSet, BoundedString, BoundsError, DEFAULT_ARRAY_MAX, Delta, DeltaStep, FixedBitSet,
    Identifier, LpVec3, MoveDelta, Movement, Position, PrefixedBytes, PrefixedVec, RestBytes,
};
pub use uuid::Uuid;

pub use generated::PACKETS;
