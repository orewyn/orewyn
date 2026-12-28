//! The integration tests of `orewyn-protocol`, linked into one binary: one link, one copy on disk.
//! A new test file is a module here (`cargo xtask check` enforces it).

mod primitives;
mod roundtrip_packets;
mod wire_shapes;

use orewyn_protocol::{Decode, Encode, decode_exact, encode_to_vec};
use proptest::prelude::*;

/// Encoding and decoding `value` gives it back.
pub(crate) fn round_trip<T: Encode + Decode + PartialEq + std::fmt::Debug>(
    value: &T,
) -> Result<(), TestCaseError> {
    let bytes = encode_to_vec(value);
    let back: T = decode_exact(&bytes).map_err(|e| TestCaseError::fail(e.to_string()))?;
    prop_assert_eq!(&back, value);
    Ok(())
}
