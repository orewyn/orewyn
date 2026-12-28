//! Tests of the random sources against fixed values from vanilla.

use super::{LegacyRandom, RandomSource, XoroshiroRandom, java_string_hash, seed_from_text};

#[test]
fn consume_count_and_legacy_draws_match_vanilla() {
    let mut x = XoroshiroRandom::new(1);
    x.consume_count(5);
    assert_eq!(x.next_long(), 2_779_418_831_538_184_155);
    let mut l = LegacyRandom::new(1);
    l.consume_count(5);
    assert_eq!(l.next_long(), 668_424_937_071_768_037);
    let mut j = LegacyRandom::new(12345);
    assert_eq!(j.next_int(), 1_553_932_502);
    assert_eq!(j.next_long(), -8_979_699_159_253_079_774);
    assert_eq!(
        j.next_double().to_bits(),
        0.917_114_702_360_203_1f64.to_bits()
    );
    assert_eq!(
        j.next_gaussian().to_bits(),
        0.236_792_117_755_552_7_f64.to_bits()
    );
    assert_eq!(
        j.next_gaussian().to_bits(),
        (-0.130_780_786_952_540_83_f64).to_bits()
    );
}

#[test]
fn position_seed_and_string_hash_match_vanilla() {
    assert_eq!(super::get_seed(10, -64, -300_000), -124_334_147_569_359);
    assert_eq!(super::get_seed(-7, 300, 123_456_789), 41_048_933_864_070);
    assert_eq!(super::get_seed(0, 0, 0), 0);
    assert_eq!(super::get_seed(1, 2, 3), -33_674_130_277_896);
    assert_eq!(super::get_seed(-5199, 40, -797), -130_231_110_148_419);
    assert_eq!(java_string_hash("minecraft:terrain"), 1_657_813_608);
    assert_eq!(java_string_hash("aquifer"), -760_080_817);
    assert_eq!(java_string_hash(""), 0);
    assert_eq!(java_string_hash("é😀"), 1_996_812);
}

#[test]
fn seed_text_is_a_number_or_its_hash() {
    assert_eq!(seed_from_text("12345"), Some(12345));
    assert_eq!(seed_from_text("-7"), Some(-7));
    assert_eq!(seed_from_text("aquifer"), Some(-760_080_817));
    assert_eq!(seed_from_text(""), None);
}

#[test]
fn bounded_values_stay_in_range() {
    let mut l = LegacyRandom::new(3);
    let mut x = XoroshiroRandom::new(3);
    for bound in [1, 2, 3, 7, 16, 100, 1 << 30, i32::MAX] {
        for _ in 0..50 {
            assert!((0..bound).contains(&l.next_int_bounded(bound)));
            assert!((0..bound).contains(&x.next_int_bounded(bound)));
        }
    }
}

#[test]
fn legacy_ints_and_bytes_match_java_util_random() {
    // new java.util.Random(42).nextInt() is -1170105035, then 234785527.
    let mut r = LegacyRandom::new(42);
    assert_eq!(r.next_int(), -1_170_105_035);
    assert_eq!(r.next_int(), 234_785_527);
    // nextBytes takes the same ints, the low byte first, and cuts off the last one.
    let mut bytes = [0; 6];
    LegacyRandom::new(42).next_bytes(&mut bytes);
    assert_eq!(bytes, [0x35, 0x9d, 0x41, 0xba, 0xf7, 0x8a]);
}
