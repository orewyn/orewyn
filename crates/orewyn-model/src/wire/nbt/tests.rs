use super::*;
use crate::wire::error::DecodeErrorKind;

/// A compound of one list of `count` empty compounds: one input byte for each.
fn many(count: i32) -> Vec<u8> {
    let mut out = vec![tag::COMPOUND, tag::LIST, 0, 1, b'l', tag::COMPOUND];
    out.extend_from_slice(&count.to_be_bytes());
    out.resize(
        out.len() + usize::try_from(count).unwrap_or(0) + 1,
        tag::END,
    );
    out
}

#[test]
fn network_nbt_over_two_mebibytes_of_memory_is_refused() {
    assert!(NbtCompound::decode(&mut many(1_000).as_slice()).is_ok());
    let big = many(100_000);
    let refused = NbtCompound::decode(&mut big.as_slice()).map_err(|e| e.kind().clone());
    assert_eq!(refused.err(), Some(DecodeErrorKind::NbtTooBig));
    assert!(NbtCompound::decode_stored(&mut big.as_slice()).is_ok());
}

#[test]
fn stored_nbt_of_a_small_file_cannot_decode_past_its_budget() {
    // 3 MB of input for over 150 MiB of values: 52 bytes of budget for each.
    let mut hostile = many(3_000_000);
    hostile.splice(1..1, [0, 0]);
    let refused = NbtCompound::decode_named(&mut hostile.as_slice()).map_err(|e| e.kind().clone());
    assert_eq!(refused.err(), Some(DecodeErrorKind::NbtTooBig));
}
