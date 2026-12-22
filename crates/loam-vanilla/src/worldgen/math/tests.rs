//! `StrictMath` values recorded from Java (`reference/MathReference.java`).

const LOG: &str = include_str!("../../../reference/math-log.txt");

fn bits(field: Option<&str>) -> u64 {
    field
        .and_then(|f| f.parse::<i64>().ok())
        .map_or(0, |v| v as u64)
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
