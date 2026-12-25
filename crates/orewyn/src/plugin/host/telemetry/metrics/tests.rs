use opentelemetry::metrics::MeterProvider as _;
use opentelemetry_sdk::metrics::SdkMeterProvider;
use orewyn_shared::world::telemetry::Attribute;

use super::*;

fn count(name: &str, value: f64, of: i64) -> Measurement {
    Measurement {
        name: name.to_owned(),
        instrument: Instrument::Counter,
        unit: "{round}".to_owned(),
        value,
        attributes: vec![Attribute {
            name: "of".to_owned(),
            value: Value::Int(of),
        }],
    }
}

#[test]
fn metrics_and_series_are_limited() {
    let meter = SdkMeterProvider::builder().build().meter("test");
    let mut metrics = Metrics::default();
    let mut record = |m| metrics.record(&meter, "acme:arena", m);
    for i in 0..256 {
        assert!(record(count("rounds", 1.0, i)).is_empty(), "{i}");
    }
    assert_eq!(record(count("rounds", 1.0, 256)).len(), 1, "one too many");
    assert!(record(count("rounds", 1.0, 3)).is_empty(), "known");
    let mut plain = |i: usize| {
        let mut m = count(&format!("m{i}"), 1.0, 0);
        m.attributes.clear();
        record(m)
    };
    let refused = (1..=32)
        .map(&mut plain)
        .filter(|b| b.contains(&"a plugin has at most 32 metrics"));
    assert_eq!(refused.count(), 1, "`rounds` is one of the 32");
}

#[test]
fn a_wrong_value_or_kind_is_left_out() {
    let meter = SdkMeterProvider::builder().build().meter("test");
    let mut metrics = Metrics::default();
    let mut record = |m| metrics.record(&meter, "acme:arena", m).len();
    assert_eq!(record(count("rounds", 1.0, 0)), 0);
    assert_eq!(record(count("rounds", -1.0, 0)), 1);
    assert_eq!(record(count("rounds", f64::NAN, 0)), 1);
    let mut gauge = count("rounds", -1.0, 0);
    gauge.instrument = Instrument::Gauge;
    assert_eq!(record(gauge.clone()), 1, "it is a counter");
    gauge.name = "waiting".to_owned();
    assert_eq!(record(gauge), 0);
}
