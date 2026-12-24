//! Values inside a byte length: tagged union bodies and length-prefixed values.

use crate::protocol::codec::{Decode, Encode, decode_exact, read_len, take, write_len};
use crate::protocol::error::{DecodeError, DecodeResult};

/// A tagged union whose tag and body can be written apart. The generator
/// implements it for every union in the schema.
pub trait TaggedUnion: Sized {
    /// Writes the tag.
    fn write_tag(&self, out: &mut Vec<u8>);
    /// Writes the body after the tag.
    fn write_body(&self, out: &mut Vec<u8>);
    /// Reads the tag.
    ///
    /// # Errors
    ///
    /// Fails if the tag cannot be read.
    fn read_tag(input: &mut &[u8]) -> DecodeResult<i64>;
    /// Reads the body for `tag`.
    ///
    /// # Errors
    ///
    /// Fails if the tag is unknown or the body is not valid.
    fn read_body(tag: i64, input: &mut &[u8]) -> DecodeResult<Self>;
}

/// The longest length-prefixed body: the largest decompressed packet.
const BODY_MAX: usize = 8_388_608;

/// A tagged union whose body has a VarInt byte length after the tag, as in
/// the item stacks a client sends.
#[derive(Debug, Clone, PartialEq)]
pub struct Delimited<U>(pub U);

impl<U: TaggedUnion> Encode for Delimited<U> {
    fn encode(&self, out: &mut Vec<u8>) {
        self.0.write_tag(out);
        let mut body = Vec::new();
        self.0.write_body(&mut body);
        write_len(out, body.len());
        out.extend_from_slice(&body);
    }
}

impl<U: TaggedUnion> Decode for Delimited<U> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let tag = U::read_tag(input)?;
        let len = read_len(input, BODY_MAX, 1, "delimited body")?;
        let mut body = take(input, len)?;
        let value = U::read_body(tag, &mut body)?;
        if !body.is_empty() {
            return Err(DecodeError::new(crate::protocol::DecodeErrorKind::TrailingBytes(
                body.len(),
            )));
        }
        Ok(Self(value))
    }
}

/// A value inside a VarInt byte length of at most `MAX`.
#[derive(Debug, Clone, PartialEq)]
pub struct LengthPrefixed<T, const MAX: usize>(pub T);

impl<T: Encode, const MAX: usize> Encode for LengthPrefixed<T, MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        let mut body = Vec::new();
        self.0.encode(&mut body);
        write_len(out, body.len());
        out.extend_from_slice(&body);
    }
}

impl<T: Decode, const MAX: usize> Decode for LengthPrefixed<T, MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let len = read_len(input, MAX, 1, "length-prefixed value")?;
        decode_exact(take(input, len)?).map(Self)
    }
}
