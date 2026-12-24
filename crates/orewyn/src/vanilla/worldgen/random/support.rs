//! `Mth.getSeed`, Java's `String.hashCode` and the seed text rule.

use crate::vanilla::worldgen::math::java;

/// `Mth.getSeed(x, y, z)`: the seed vanilla derives from a block position.
#[must_use]
pub fn get_seed(x: i32, y: i32, z: i32) -> i64 {
    let l = i64::from(x.wrapping_mul(3_129_871))
        ^ i64::from(z).wrapping_mul(116_129_781)
        ^ i64::from(y);
    l.wrapping_mul(l)
        .wrapping_mul(42_317_861)
        .wrapping_add(l.wrapping_mul(11))
        >> 16
}

/// Java's `String.hashCode()`: 31-based over UTF-16 code units.
#[must_use]
pub fn java_string_hash(text: &str) -> i32 {
    text.encode_utf16().fold(0i32, |h, unit| {
        h.wrapping_mul(31).wrapping_add(i32::from(unit))
    })
}

/// The world seed for a seed given as text, as vanilla's world options do:
/// text that parses as a `long` is that number, anything else hashes.
/// Empty text is not a seed; the caller picks a random one.
#[must_use]
pub fn seed_from_text(text: &str) -> Option<i64> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    Some(
        text.parse::<i64>()
            .unwrap_or_else(|_| i64::from(java_string_hash(text))),
    )
}

/// `Util.shuffle`: swaps from the last index down to the second.
pub fn shuffle<T, R: super::RandomSource>(list: &mut [T], random: &mut R) {
    for i in (2..=list.len()).rev() {
        let swap_to = java::index(random.next_int_bounded(java::count(i)));
        list.swap(i - 1, swap_to);
    }
}
