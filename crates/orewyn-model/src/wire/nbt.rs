//! Network NBT: binary named tags, with a nameless root. The types are those of
//! [`orewyn_nbt`]; this module gives them the codec traits of the wire.

use orewyn_nbt::read_network;
pub use orewyn_nbt::{MAX_DEPTH, MixedListError, Nbt, NbtCompound, NbtList, path, snbt};
pub use orewyn_nbt::{tag, write_length, write_string};

use crate::wire::codec::{Decode, Encode};
use crate::wire::error::{DecodeError, DecodeResult};

#[cfg(test)]
mod tests;

/// Network NBT: a tag type, then the payload. No root name.
impl Encode for Nbt {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(self.id());
        self.write_payload(out);
    }
}

impl Decode for Nbt {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let id = u8::decode(input)?;
        if id == tag::END {
            return Err(DecodeError::malformed("NBT", "root is an end tag"));
        }
        read_network(id, input)
    }
}

/// Network NBT that may be absent: an end tag means absent.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OptionalNbt(pub Option<Nbt>);

impl Encode for OptionalNbt {
    fn encode(&self, out: &mut Vec<u8>) {
        match &self.0 {
            Some(nbt) => nbt.encode(out),
            None => out.push(tag::END),
        }
    }
}

impl Decode for OptionalNbt {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let id = u8::decode(input)?;
        if id == tag::END {
            return Ok(Self(None));
        }
        read_network(id, input).map(|n| Self(Some(n)))
    }
}

/// An NBT compound as the root of network NBT.
impl Encode for NbtCompound {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(tag::COMPOUND);
        self.write_payload(out);
    }
}

impl Decode for NbtCompound {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        match Nbt::decode(input)? {
            Nbt::Compound(c) => Ok(c),
            _ => Err(DecodeError::malformed("NBT", "root is not a compound")),
        }
    }
}
