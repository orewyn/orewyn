//! `StrictMath` values recorded from Java (`reference/MathReference.java`).

const LOG: &str = include_str!("../../../../reference/vanilla/math-log.txt");

fn bits(field: Option<&str>) -> u64 {
    field
        .and_then(|f| f.parse::<i64>().ok())
        .map_or(0, i64::cast_unsigned)
}

#[test]
fn log_matches_strict_math() {
    let mut rows = 0;
    for line in LOG.lines() {
        let mut fields = line.split(' ').skip(1);
        let x = f64::from_bits(bits(fields.next()));
        let expected = bits(fields.next());
        assert_eq!(super::log(x).to_bits(), expected, "log({x:e})");
        rows += 1;
    }
    assert!(rows > 300);
}

mod floor {
    use proptest::prelude::*;

    #[allow(
        clippy::cast_possible_truncation,
        reason = "the saturating cast is what is compared with"
    )]
    fn same(v: f64) {
        assert_eq!(super::super::floor(v), v.floor() as i32, "floor({v:e})");
    }

    #[test]
    fn matches_at_the_edges() {
        let ends = [
            0.0,
            1.0,
            f64::from(i32::MAX),
            f64::from(i32::MIN),
            9.0e18,
            1.0e300,
        ];
        for end in ends.into_iter().chain([f64::INFINITY, f64::NAN]) {
            for v in [end, end - 0.5, end + 0.5, end - 1.0, end + 1.0] {
                for v in [v, v.next_up(), v.next_down()] {
                    same(v);
                    same(-v);
                }
            }
        }
    }

    proptest! {
        #![proptest_config(ProptestConfig::with_cases(100_000))]

        #[test]
        fn matches_for_every_input(bits in any::<u64>(), near in -3.0e9_f64..3.0e9) {
            same(f64::from_bits(bits));
            same(near);
        }
    }
}
