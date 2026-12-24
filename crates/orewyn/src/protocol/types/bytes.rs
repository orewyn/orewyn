//! Byte buffers: prefixed, and the rest of a packet.

use std::fmt;
use std::ops::Deref;

use crate::protocol::codec::{Decode, Encode, read_len, take, write_len};
use crate::protocol::error::{DecodeError, DecodeResult};

use super::BoundsError;

/// Bytes with a VarInt length prefix, at most `MAX` bytes.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct PrefixedBytes<const MAX: usize>(Vec<u8>);

/// All bytes up to the end of the packet, at most `MAX` bytes.
#[derive(Clone, PartialEq, Eq, Hash, Default)]
pub struct RestBytes<const MAX: usize>(Vec<u8>);

macro_rules! byte_buffer {
    ($name:ident, $what:literal) => {
        impl<const MAX: usize> $name<MAX> {
            /// Makes the buffer.
            ///
            /// # Errors
            ///
            /// Fails if `bytes` is longer than `MAX`.
            pub fn new(bytes: Vec<u8>) -> Result<Self, BoundsError> {
                if bytes.len() > MAX {
                    return Err(BoundsError {
                        what: $what,
                        len: bytes.len(),
                        max: MAX,
                    });
                }
                Ok(Self(bytes))
            }

            /// Returns the inner bytes.
            #[must_use]
            pub fn into_vec(self) -> Vec<u8> {
                self.0
            }
        }

        impl<const MAX: usize> Deref for $name<MAX> {
            type Target = [u8];
            fn deref(&self) -> &[u8] {
                &self.0
            }
        }

        impl<const MAX: usize> fmt::Debug for $name<MAX> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                write!(f, "{}({} bytes)", stringify!($name), self.0.len())
            }
        }

        impl<const MAX: usize> TryFrom<Vec<u8>> for $name<MAX> {
            type Error = BoundsError;
            fn try_from(bytes: Vec<u8>) -> Result<Self, BoundsError> {
                Self::new(bytes)
            }
        }
    };
}
byte_buffer!(PrefixedBytes, "byte array");
byte_buffer!(RestBytes, "remaining bytes");

impl<const MAX: usize> Encode for PrefixedBytes<MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        write_len(out, self.0.len());
        out.extend_from_slice(&self.0);
    }
}

impl<const MAX: usize> Decode for PrefixedBytes<MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        let len = read_len(input, MAX, 1, "byte array")?;
        Ok(Self(take(input, len)?.to_vec()))
    }
}

impl<const MAX: usize> Encode for RestBytes<MAX> {
    fn encode(&self, out: &mut Vec<u8>) {
        out.extend_from_slice(&self.0);
    }
}

impl<const MAX: usize> Decode for RestBytes<MAX> {
    fn decode(input: &mut &[u8]) -> DecodeResult<Self> {
        if input.len() > MAX {
            return Err(DecodeError::too_long("remaining bytes", input.len(), MAX));
        }
        let bytes = input.to_vec();
        *input = &[];
        Ok(Self(bytes))
    }
}
