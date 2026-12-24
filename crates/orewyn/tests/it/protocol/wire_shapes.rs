//! The play wire shapes that are not plain fields: low-precision vectors,
//! moves, and lists closed by a marker, chained by a bit, or sharing a mask.

use orewyn::protocol::arbitrary as arb;
use orewyn::protocol::{
    Chained, Decode, Delta, Encode, LpVec3, MoveDelta, Movement, Terminated, VarInt, decode_exact,
    encode_to_vec,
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
    fn lp_vec3_round_trips(v in arb::lp_vec3()) {
        round_trip(&v)?;
    }

    #[test]
    fn move_delta_round_trips(m in arb::move_delta()) {
        round_trip(&m)?;
    }

    #[test]
    fn terminated_round_trips(t in arb::terminated::<_, 255, 256>(any::<i32>())) {
        round_trip(&t)?;
    }

    #[test]
    fn chained_round_trips(c in arb::chained::<_, 64>(any::<i32>())) {
        round_trip(&c)?;
    }

    #[test]
    fn random_bytes_never_panic(bytes in proptest::collection::vec(any::<u8>(), 0..64)) {
        let _ = decode_exact::<LpVec3>(&bytes);
        let _ = decode_exact::<MoveDelta>(&bytes);
        let _ = decode_exact::<Terminated<i32, 255, 256>>(&bytes);
        let _ = decode_exact::<Chained<i32, 64>>(&bytes);
    }
}

/// Vectors and their bytes from vanilla's `LpVec3.write`, with what
/// vanilla's `LpVec3.read` gives back.
type Xyz = (f64, f64, f64);

const VANILLA: [(Xyz, &[u8], Xyz); 7] = [
    ((0.0, 0.0, 0.0), &[0x00], (0.0, 0.0, 0.0)),
    ((1e-6, 0.0, 0.0), &[0x00], (0.0, 0.0, 0.0)),
    (
        (0.5, -0.25, 1.0),
        &[0xf9, 0xff, 0xff, 0xfc, 0xbf, 0xfe],
        (0.500_030_519_440_883_8, -0.250_015_259_720_441_9, 1.0),
    ),
    (
        (1.0, 2.0, 3.0),
        &[0xa3, 0xaa, 0xff, 0xfd, 0xaa, 0xa6],
        (0.999_999_999_999_999_8, 2.0, 3.0),
    ),
    (
        (-3.5, 0.125, 2.75),
        &[0x04, 0x40, 0xd7, 0xfd, 0x07, 0xfc, 0x01],
        (
            -3.499_969_480_559_116,
            0.125_007_629_860_220_96,
            2.749_923_701_397_790_4,
        ),
    ),
    (
        (1000.5, -0.001, 7.0),
        &[0xb5, 0xff, 0x80, 0xe4, 0xff, 0xff, 0xfa, 0x01],
        (1_000.511_200_634_804_3, 0.0, 7.026_490_874_687_134),
    ),
    (
        (-1e9, 5e8, 1.0),
        &[0x04, 0x00, 0x7f, 0xff, 0x7f, 0xfc, 0x80, 0xe5, 0x9a, 0x77],
        (-1e9, 500_030_519.440_883_8, 0.0),
    ),
];

#[test]
fn lp_vec3_matches_vanilla() {
    for ((x, y, z), bytes, back) in VANILLA {
        let v = LpVec3::from_xyz(x, y, z);
        assert_eq!(encode_to_vec(&v), bytes, "encoding ({x}, {y}, {z})");
        let decoded: LpVec3 = decode_exact(bytes).unwrap();
        assert_eq!(decoded, v);
        assert_eq!(decoded.to_xyz(), back, "decoding ({x}, {y}, {z})");
    }
}

#[test]
fn terminated_list_ends_at_its_marker() {
    let list = Terminated::<i32, 255, 256>::new(vec![(3, 7)]).unwrap();
    assert_eq!(encode_to_vec(&list), [3, 0, 0, 0, 7, 255]);
    assert!(Terminated::<i32, 255, 256>::new(vec![(255, 7)]).is_none());
    assert!(decode_exact::<Terminated<i32, 255, 256>>(&[3, 0, 0, 0, 7]).is_err());
}

#[test]
fn chained_list_sets_the_high_bit_on_all_but_the_last() {
    let list = Chained::<u8, 64>::new(vec![(0, 1), (5, 2)]).unwrap();
    assert_eq!(encode_to_vec(&list), [0x80, 1, 5, 2]);
    assert!(Chained::<u8, 64>::new(Vec::new()).is_none());
}

#[test]
fn chained_list_over_its_limit_fails() {
    let bytes: Vec<u8> = std::iter::repeat_n([0x80u8, 0], 65).flatten().collect();
    assert!(decode_exact::<Chained<u8, 64>>(&bytes).is_err());
}

#[test]
fn linear_move_is_one_varint_and_a_delta() {
    let m = MoveDelta {
        on_ground: true,
        movement: Movement::Linear(Delta { x: 1, y: -1, z: 0 }),
    };
    let mut want = encode_to_vec(&VarInt(1));
    want.extend_from_slice(&[0, 1, 0xff, 0xff, 0, 0]);
    assert_eq!(encode_to_vec(&m), want);
}

#[test]
fn stepped_move_claiming_more_steps_than_bytes_fails() {
    // on_ground false, 1000 steps, then a start flag and nothing else.
    let mut bytes = encode_to_vec(&VarInt(1000 << 1));
    bytes.push(0);
    assert!(decode_exact::<MoveDelta>(&bytes).is_err());
}
