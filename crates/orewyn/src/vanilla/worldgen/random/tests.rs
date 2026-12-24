//! Tests against values recorded from the vanilla server's own classes
//! (`reference/RandomReference.java`, output in `reference/random.txt`).

use super::{
    JavaRandom, LegacyRandom, PositionalFactory, RandomSource, XoroshiroRandom, java_string_hash,
    seed_from_text,
};

const REFERENCE: &str = include_str!("../../../../reference/vanilla/random.txt");

/// Gaussians to 12 digits. Vanilla calls `Math.log`, which `HotSpot` on `x86-64` runs
/// as an Intel libm routine that differs from `StrictMath.log` in the last bit for
/// about 7 in 100 inputs; this port is fdlibm.
// ponytail: gaussians can differ in the last bit. Upgrade path: port the Intel
// libm `log` if a worldgen step that draws gaussians shows a parity difference.
fn rounded(v: f64) -> String {
    format!("{v:.12e}")
}

/// The Java line for a source, as Rust values in the same order.
fn dump<R: RandomSource>(r: &mut R) -> Vec<String> {
    let mut out = vec![r.next_int().to_string(), r.next_int_bounded(10).to_string()];
    out.push(r.next_int_bounded(16).to_string());
    out.push(r.next_int_bounded(1_000_003).to_string());
    out.push(r.next_long().to_string());
    out.push(r.next_boolean().to_string());
    out.push(r.next_float().to_bits().to_string());
    out.push(r.next_double().to_bits().to_string());
    out.push(rounded(r.next_gaussian()));
    out.push(rounded(r.next_gaussian()));
    out.push(r.next_int_between(5, 9).to_string());
    out.push(r.next_int_between_inclusive(-3, 3).to_string());
    out.push(r.triangle(1.0, 2.0).to_bits().to_string());
    out
}

/// The same fields from a reference line, floats turned into bits.
fn expected(line: &str) -> Vec<String> {
    let fields: Vec<&str> = line.split(' ').collect();
    fields
        .iter()
        .enumerate()
        .map(|(i, f)| match i {
            6 => f
                .parse::<f32>()
                .map(|v| v.to_bits().to_string())
                .unwrap_or_default(),
            8 | 9 => f.parse::<f64>().map(rounded).unwrap_or_default(),
            7 | 12 => f
                .parse::<f64>()
                .map(|v| v.to_bits().to_string())
                .unwrap_or_default(),
            _ => (*f).to_string(),
        })
        .collect()
}

fn line(name: &str) -> Vec<String> {
    let prefix = format!("{name}: ");
    let found = REFERENCE.lines().find_map(|l| l.strip_prefix(&prefix));
    expected(found.unwrap_or("missing"))
}

#[test]
fn legacy_and_xoroshiro_match_vanilla() {
    for seed in [0i64, 42, -1, 8_675_309, i64::MIN] {
        assert_eq!(
            dump(&mut LegacyRandom::new(seed)),
            line(&format!("legacy {seed}")),
            "legacy {seed}"
        );
        assert_eq!(
            dump(&mut XoroshiroRandom::new(seed)),
            line(&format!("xoro {seed}")),
            "xoro {seed}"
        );
    }
}

#[test]
fn positional_factories_match_vanilla() {
    let lf = LegacyRandom::new(7).fork_positional();
    assert_eq!(dump(&mut lf.at(10, -64, -300_000)), line("lf.at"));
    assert_eq!(
        dump(&mut lf.with_hash_of("minecraft:offset")),
        line("lf.hash")
    );
    assert_eq!(dump(&mut lf.with_seed(99)), line("lf.seed"));
    let xf = XoroshiroRandom::new(7).fork_positional();
    assert_eq!(dump(&mut xf.at(10, -64, -300_000)), line("xf.at"));
    assert_eq!(
        dump(&mut xf.with_hash_of("minecraft:offset")),
        line("xf.hash")
    );
    assert_eq!(dump(&mut xf.with_hash_of("é😀")), line("xf.hash2"));
    assert_eq!(dump(&mut xf.with_seed(99)), line("xf.seed"));
}

#[test]
fn fork_matches_vanilla() {
    // The reference forks the same generator after `forkPositional`.
    let mut l = LegacyRandom::new(7);
    let _ = l.fork_positional();
    assert_eq!(dump(&mut l.fork()), line("lfork"));
    let mut x = XoroshiroRandom::new(7);
    let _ = x.fork_positional();
    assert_eq!(dump(&mut x.fork()), line("xfork"));
}

#[test]
fn consume_count_and_java_random_match_vanilla() {
    let mut x = XoroshiroRandom::new(1);
    x.consume_count(5);
    assert_eq!(x.next_long(), 2_779_418_831_538_184_155);
    let mut l = LegacyRandom::new(1);
    l.consume_count(5);
    assert_eq!(l.next_long(), 668_424_937_071_768_037);
    let mut j = JavaRandom::new(12345);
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
