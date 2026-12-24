//! `WorldgenRandom` against the vanilla class
//! (`reference/WorldgenRandomReference.java`, output in `reference/worldgen_random.txt`).

use super::{RandomSource, WorldgenRandom};

const REFERENCE: &str = include_str!("../../../../reference/vanilla/worldgen_random.txt");

#[test]
fn decoration_and_feature_seeds_match_vanilla() {
    let mut checked = 0;
    for line in REFERENCE.lines() {
        let (head, tail) = line.split_once(": ").expect("reference line has a colon");
        let (values, feature) = tail.split_once(" | ").expect("reference line has a bar");
        let head: Vec<&str> = head.split(' ').collect();
        let seed: i64 = head[1].parse().expect("seed");
        let (x, z): (i32, i32) = (head[2].parse().expect("x"), head[3].parse().expect("z"));
        let mut r = WorldgenRandom::new(0);
        let decoration = r.set_decoration_seed(seed, x, z);
        let got = [
            decoration.to_string(),
            r.next_int_bounded(16).to_string(),
            r.next_int_bounded(7).to_string(),
            r.next_float().to_bits().to_string(),
            r.next_double().to_bits().to_string(),
            r.next_long().to_string(),
            r.next_boolean().to_string(),
            r.next_int_bounded(64).to_string(),
            r.next_int().to_string(),
        ];
        assert_eq!(got.join(" "), values, "decoration {seed} {x} {z}");
        r.set_feature_seed(decoration, 17, 3);
        let got = [
            r.next_int_bounded(1000).to_string(),
            r.next_int_bounded(8).to_string(),
            r.next_float().to_bits().to_string(),
        ];
        assert_eq!(got.join(" "), feature, "feature {seed} {x} {z}");
        checked += 1;
    }
    assert!(checked >= 6);
}
