//! The order against the JDK's `HashSet` (`reference/HashSetReference.java`).

use super::java_set_order;

const REFERENCE: &str = include_str!("../../../../reference/hash_set.txt");

/// The position lists of the Java program.
fn positions(set: i32, size: i32) -> Vec<[i32; 3]> {
    (0..size)
        .map(|i| match set {
            0 => [i / 30 - 8, 60 + i * 7 % 9, i % 30 - 8],
            1 => [i / 17 + 4000, -30 + i * 5 % 13, i % 17 - 6000],
            2 => [i * 64, 0, 0],
            3 => [i * 256, 0, 0],
            4 => [(size - i) * 128, 0, 0],
            5 => [i * 37 % 1009 * 64, i % 3, 0],
            _ => [i * 1024 + i % 2 * 64, 0, i % 5],
        })
        .collect()
}

#[test]
fn orders_match_the_jdk() {
    let mut failed = Vec::new();
    for line in REFERENCE.lines() {
        let words: Vec<i64> = line.split(' ').map(|w| w.parse().unwrap()).collect();
        let all = positions(words[0] as i32, words[1] as i32);
        let hash = java_set_order(&all).iter().fold(0_i64, |h, p| {
            let index = all.iter().position(|q| q == p).unwrap();
            h.wrapping_mul(31).wrapping_add(index as i64)
        });
        if hash != words[2] {
            failed.push(line);
        }
    }
    assert!(failed.is_empty(), "{failed:?}");
}
