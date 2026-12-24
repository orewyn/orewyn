//! UUIDs, options, fixed arrays and boxes.

use super::{Decode, Encode, take_array};
use crate::protocol::error::{DecodeError, DecodeResult};

impl Encode for uuid::Uuid {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(self.as_bytes());
    }
}

impl Decode for uuid::Uuid {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        Ok(Self::from_bytes(take_array(input)?))
    }
}

/// A value prefixed by a boolean: `false` means absent.
impl<T: Encode> Encode for Option<T> {
    fn encode(&self, out: &mut Vec<u8>) {
        match self {
            Some(v) => {
                true.encode(out);
                v.encode(out);
            }
            None => false.encode(out),
        }
    }
}

impl<T: Decode> Decode for Option<T> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        if bool::decode(input)? {
            T::decode(input).map(Some)
        } else {
            Ok(None)
        }
    }
}

impl<T: Encode, const N: usize> Encode for [T; N] {
    fn encode(&self, out: &mut Vec<u8>) {
        for v in self {
            v.encode(out);
        }
    }
}

impl<T: Decode, const N: usize> Decode for [T; N] {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let mut items = Vec::with_capacity(N.min(input.len()));
        for _ in 0..N {
            items.push(T::decode(input)?);
        }
        items
            .try_into()
            .map_err(|_| DecodeError::malformed("fixed array", "wrong length"))
    }
}

impl<T: Encode + ?Sized> Encode for Box<T> {
    fn encode(&self, out: &mut Vec<u8>) {
        (**self).encode(out);
    }
}

impl<T: Decode> Decode for Box<T> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        T::decode(input).map(Box::new)
    }
}
