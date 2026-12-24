//! Big-endian numbers and booleans.

use super::{Decode, Encode, take_array};
use crate::protocol::error::{DecodeError, DecodeResult};

macro_rules! be_number {
    ($($t:ty),*) => {$(
        impl Encode for $t {
            fn encode(&self, out: &mut Vec<u8>) {
                out.extend_from_slice(&self.to_be_bytes());
            }
        }
        impl Decode for $t {
            fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
                Ok(<$t>::from_be_bytes(take_array(input)?))
            }
        }
    )*};
}
be_number!(i8, u8, i16, u16, i32, i64, u64, f32, f64);

impl Encode for bool {
    fn encode(&self, out: &mut Vec<u8>) {
        out.push(u8::from(*self));
    }
}

impl Decode for bool {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        match u8::decode(input)? {
            0 => Ok(false),
            1 => Ok(true),
            n => Err(DecodeError::invalid("bool", n)),
        }
    }
}
