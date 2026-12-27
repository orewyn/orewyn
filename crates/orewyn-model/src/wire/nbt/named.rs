//! Stored NBT: a compound with a root name, as in region files and `level.dat`.

use super::{Nbt, NbtCompound, mutf8, read, tag};
use crate::wire::codec::Decode;
use crate::wire::error::{DecodeError, DecodeResult};
use orewyn_shared::world::tag::binary::write_string;

impl NbtCompound {
    /// Writes the compound as stored NBT (region files, `level.dat`): the
    /// compound tag type, the root name, then the payload.
    pub fn encode_named(&self, name: &str, out: &mut Vec<u8>) {
        out.push(tag::COMPOUND);
        write_string(name, out);
        self.write_payload(out);
    }

    /// Reads stored NBT: a compound with a root name. Returns the name and
    /// the compound, and leaves the rest of `input` after it.
    ///
    /// # Errors
    ///
    /// Fails if the root is not a compound, the input is malformed, or the value takes
    /// more than 100 MiB of memory.
    pub fn decode_named(input: &mut &[u8]) -> DecodeResult<(String, Self)> {
        if u8::decode(input)? != tag::COMPOUND {
            return Err(DecodeError::malformed("NBT", "root is not a compound"));
        }
        let name = mutf8::read_mutf8(input)?;
        match read::stored(tag::COMPOUND, input)? {
            Nbt::Compound(c) => Ok((name, c)),
            _ => Err(DecodeError::malformed("NBT", "root is not a compound")),
        }
    }
}

impl NbtCompound {
    /// Reads network NBT that this instance wrote to disk itself, so the
    /// memory budget of client data does not apply: that of stored NBT does.
    ///
    /// # Errors
    ///
    /// Fails if the root is not a compound, or the input is malformed.
    pub fn decode_stored(input: &mut &[u8]) -> DecodeResult<Self> {
        if u8::decode(input)? != tag::COMPOUND {
            return Err(DecodeError::malformed("NBT", "root is not a compound"));
        }
        match read::stored(tag::COMPOUND, input)? {
            Nbt::Compound(c) => Ok(c),
            _ => Err(DecodeError::malformed("NBT", "root is not a compound")),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn named_root_round_trips() {
        let c = NbtCompound::new().with("DataVersion", Nbt::Int(4_000));
        let mut out = Vec::new();
        c.encode_named("", &mut out);
        assert_eq!(out.get(..3), Some(&[10u8, 0, 0][..]));
        let mut input = out.as_slice();
        let (name, back) = NbtCompound::decode_named(&mut input).unwrap();
        assert_eq!(name, "");
        assert_eq!(back, c);
        assert!(input.is_empty());
    }

    #[test]
    fn named_root_must_be_a_compound() {
        assert!(NbtCompound::decode_named(&mut &[9u8, 0, 0][..]).is_err());
    }
}
