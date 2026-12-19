//! Primitive types, NBT, text components and generated Java Edition packet codecs.
//!
//! Everything here is pure: no I/O. [`Decode`] never panics and checks every
//! length against a limit before it allocates.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing)]

mod codec;
mod error;
mod generic;
mod nbt;
mod packet;
mod text;
mod types;

#[cfg(feature = "proptest")]
pub mod arbitrary;
#[allow(
    clippy::too_many_lines,
    clippy::match_same_arms,
    clippy::struct_excessive_bools,
    reason = "generated code follows the schema: one match arm per variant, vanilla field layouts"
)]
pub mod generated;

pub use codec::{
    Decode, Encode, VarInt, VarLong, decode_exact, encode_to_vec, read_len, read_varint, take,
    write_len, write_varint,
};
pub use error::{DecodeError, DecodeErrorKind, DecodeResult};
pub use generic::{Delimited, Either, IdOr, IdSet, LengthPrefixed, Patch, TaggedUnion};
pub use nbt::{MAX_DEPTH as NBT_MAX_DEPTH, MixedListError, Nbt, NbtCompound, NbtList, OptionalNbt};
pub use packet::{Direction, Packet, PacketInfo, State, marker};
pub use text::{JsonText, TextComponent};
pub use types::{
    Angle, BitSet, BoundedString, BoundsError, DEFAULT_ARRAY_MAX, FixedBitSet, Identifier,
    Position, PrefixedBytes, PrefixedVec, RestBytes, read_str, write_str,
};
pub use uuid::Uuid;

pub use generated::{PACKETS, PROTOCOL_VERSION, VERSION_NAME};
