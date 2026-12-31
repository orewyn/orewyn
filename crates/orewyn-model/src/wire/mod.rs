//! Binary primitives and NBT, as Java Edition writes them: on the network and in
//! its world files. Storage and the packet codecs share them, so a build without
//! the Java protocol still reads worlds.
//!
//! Bounded zstd, which storage and the packed chunks compress with, is here too.
//! Everything here is pure: no I/O. [`Decode`] never panics and checks every
//! length against a limit before it allocates.
#![forbid(unsafe_code)]
#![deny(missing_docs)]
#![deny(clippy::indexing_slicing)]

pub mod codec;
pub mod nbt;
mod string;
pub mod zstd;

pub use codec::{
    Decode, Encode, VarInt, VarLong, decode_exact, encode_to_vec, read_len, read_varint, take,
    write_len, write_varint,
};
pub use error::{DecodeError, DecodeErrorKind, DecodeResult};
pub use nbt::snbt;
pub use nbt::{MAX_DEPTH as NBT_MAX_DEPTH, MixedListError, Nbt, NbtCompound, NbtList, OptionalNbt};
pub use orewyn_nbt::error;
pub use string::{read_str, write_str};
