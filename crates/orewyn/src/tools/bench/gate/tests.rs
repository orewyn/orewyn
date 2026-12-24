use super::*;
use crate::tools::bench::analysis::Curve;
use crate::tools::bench::curve::Fit;

fn curve(metric: &str, class: Class, repeats: &[Class], unit_cost: f64) -> Curve {
    Curve {
        metric: metric.into(),
        unit: "x".into(),
        fit: Some(Fit {
            exponent: 1.9,
            intercept: 0.0,
            r2: 0.99,
        }),
        class,
        unclear: false,
        repeat_classes: repeats.to_vec(),
        unit_cost,
        points: vec![(8.0, 10.0 * unit_cost), (16.0, 20.0 * unit_cost)],
    }
}

fn analysis(curves: Vec<Curve>) -> Analysis {
    Analysis {
        scenario: "a:b".into(),
        unit: "thing".into(),
        curves,
        schedule_hashes: BTreeMap::new(),
        invalid: Vec::new(),
        codec_failures: Vec::new(),
        queue_full_at: None,
    }
}

fn curves() -> Curves {
    Curves::parse(
        "format = 1\n[margins]\ncounter = 2.0\nallocation = 25.0\ntime = 15.0\nmemory = 15.0\n\
         [scenario.\"a:b\"]\ndefault = \"linear\"\n",
    )
    .unwrap()
}

use Class::{Linear, Quadratic};

#[test]
fn a_curve_above_its_class_in_two_of_three_repeats_fails_and_names_the_exponent() {
    let a = analysis(vec![curve(
        "cpu-ms-per-tick",
        Quadratic,
        &[Quadratic, Linear, Quadratic],
        1.0,
    )]);
    let v = evaluate(&a, &curves(), None);
    assert_eq!(v.failures.len(), 1);
    let text = v.failures[0].to_string();
    assert!(
        text.contains("a:b") && text.contains("cpu-ms-per-tick") && text.contains("1.90"),
        "{text}"
    );
}

#[test]
fn one_noisy_repeat_in_three_does_not_fail() {
    let a = analysis(vec![curve(
        "cpu-ms-per-tick",
        Linear,
        &[Quadratic, Linear, Linear],
        1.0,
    )]);
    assert!(evaluate(&a, &curves(), None).passes());
}

#[test]
fn a_counter_over_two_percent_fails_and_a_time_under_fifteen_does_not() {
    let a = analysis(vec![
        curve("packets-out", Linear, &[Linear], 103.0),
        curve("cpu-ms-per-tick", Linear, &[Linear], 114.0),
    ]);
    let base: BTreeMap<String, f64> = [
        ("packets-out".to_owned(), 100.0),
        ("cpu-ms-per-tick".to_owned(), 100.0),
    ]
    .into();
    let v = evaluate(&a, &curves(), Some(&base));
    assert_eq!(v.failures.len(), 1, "{:?}", v.failures);
    assert!(v.failures[0].to_string().contains("packets-out"));
}

#[test]
fn an_invalid_run_is_neither_a_pass_nor_a_fail() {
    let mut a = analysis(vec![curve("allocs", Quadratic, &[Quadratic], 1.0)]);
    a.invalid.push((64, "the swarm is the bottleneck".into()));
    let v = evaluate(&a, &curves(), None);
    assert!(v.failures.is_empty() && !v.invalid.is_empty() && !v.passes());
}

#[test]
fn a_codec_failure_fails() {
    let mut a = analysis(Vec::new());
    a.codec_failures
        .push("b0p1: Play 0x2b encodes to different bytes".into());
    assert_eq!(evaluate(&a, &curves(), None).failures.len(), 1);
}
