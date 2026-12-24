//! VarInt, VarLong, strings, NBT and text components round-trip, and bad
//! input fails with an error instead of a panic.

use orewyn::protocol::arbitrary as arb;
use orewyn::protocol::{
    BitSet, BoundedString, Decode, DecodeErrorKind, Encode, Nbt, TextComponent, VarInt, VarLong,
    decode_exact, encode_to_vec,
};
use proptest::prelude::*;

fn round_trip<T: Encode + Decode + PartialEq + std::fmt::Debug>(
    value: &T,
) -> Result<(), TestCaseError> {
    let bytes = encode_to_vec(value);
    let back: T = decode_exact(&bytes).map_err(|e| TestCaseError::fail(e.to_string()))?;
    prop_assert_eq!(&back, value);
    Ok(())
}

proptest! {
    #[test]
    fn varint_round_trips(v in any::<i32>()) {
        round_trip(&VarInt(v))?;
        prop_assert!(encode_to_vec(&VarInt(v)).len() <= 5);
    }

    #[test]
    fn varlong_round_trips(v in any::<i64>()) {
        round_trip(&VarLong(v))?;
        prop_assert!(encode_to_vec(&VarLong(v)).len() <= 10);
    }

    #[test]
    fn nbt_round_trips(n in arb::nbt()) {
        round_trip(&n)?;
    }

    #[test]
    fn text_round_trips(t in arb::text_component()) {
        round_trip(&t)?;
    }

    #[test]
    fn strings_round_trip(s in arb::bounded_string::<64>()) {
        round_trip(&s)?;
    }

    #[test]
    fn random_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        let _ = decode_exact::<Nbt>(&bytes);
        let _ = decode_exact::<TextComponent>(&bytes);
        let _ = decode_exact::<BoundedString<16>>(&bytes);
        let _ = decode_exact::<VarLong>(&bytes);
    }
}

#[test]
fn varint_matches_known_bytes() {
    let cases: [(i32, &[u8]); 6] = [
        (0, &[0x00]),
        (1, &[0x01]),
        (127, &[0x7f]),
        (128, &[0x80, 0x01]),
        (25565, &[0xdd, 0xc7, 0x01]),
        (-1, &[0xff, 0xff, 0xff, 0xff, 0x0f]),
    ];
    for (value, bytes) in cases {
        assert_eq!(encode_to_vec(&VarInt(value)), bytes);
        assert_eq!(decode_exact::<VarInt>(bytes).unwrap(), VarInt(value));
    }
}

#[test]
fn varint_longer_than_five_bytes_fails() {
    let err = decode_exact::<VarInt>(&[0x80, 0x80, 0x80, 0x80, 0x80, 0x01]).unwrap_err();
    assert_eq!(err.kind(), &DecodeErrorKind::VarIntTooLong);
}

#[test]
fn string_over_its_limit_fails_before_reading_it() {
    // Claims 4 MiB of string with only a few bytes present.
    let mut bytes = encode_to_vec(&VarInt(4 * 1024 * 1024));
    bytes.extend_from_slice(b"abc");
    let err = decode_exact::<BoundedString<16>>(&bytes).unwrap_err();
    assert!(
        matches!(err.kind(), DecodeErrorKind::TooLong { .. }),
        "{err}"
    );
}

#[test]
fn deeply_nested_nbt_fails() {
    // 600 nested lists of lists: over the depth limit of 512.
    let mut bytes = vec![9u8];
    for _ in 0..600 {
        bytes.extend_from_slice(&[9, 0, 0, 0, 1]);
    }
    bytes.extend_from_slice(&[0, 0, 0, 0, 0]);
    let err = decode_exact::<Nbt>(&bytes).unwrap_err();
    assert_eq!(err.kind(), &DecodeErrorKind::NbtTooDeep);
}

#[test]
fn bitset_is_a_byte_array_as_vanilla_sends_it() {
    // Vanilla's BitSet codec writes `BitSet.toByteArray()` with a VarInt
    // length: bits 0 and 2 are one byte, 0x05.
    let bytes = [0x01, 0x05];
    let set: BitSet = decode_exact(&bytes).unwrap();
    assert!(set.get(0) && !set.get(1) && set.get(2) && !set.get(8));
    assert_eq!(encode_to_vec(&set), bytes);
}
