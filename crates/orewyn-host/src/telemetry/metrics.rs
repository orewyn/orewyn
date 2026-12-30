//! The metrics of one plugin, and how many of them there can be: each set of attributes is a
//! series that the instance and the collector keep for as long as they run.

use std::collections::{BTreeMap, BTreeSet};
use std::fmt::Write as _;

use opentelemetry::KeyValue;
use opentelemetry::metrics::{Counter, Gauge, Histogram, Meter};
use orewyn_shared::world::telemetry::{Instrument, Measurement, Value};

use super::Broken;
use super::names::Namespace;

/// Most metrics of one plugin.
const MAX_METRICS: usize = 32;
/// Most sets of attributes of one plugin, over all its metrics.
const MAX_SERIES: usize = 256;

/// The bounds of the buckets of a histogram in seconds, as the HTTP conventions have them.
const SECONDS: [f64; 14] = [
    0.005, 0.01, 0.025, 0.05, 0.075, 0.1, 0.25, 0.5, 0.75, 1.0, 2.5, 5.0, 7.5, 10.0,
];

/// The metrics of one plugin.
#[derive(Default)]
pub(super) struct Metrics {
    by_name: BTreeMap<String, Handle>,
    /// The sets of attributes so far, each with its metric before it.
    series: BTreeSet<String>,
}

enum Handle {
    Counter(Counter<f64>),
    Gauge(Gauge<f64>),
    Histogram(Histogram<f64>),
}

impl Handle {
    fn new(meter: &Meter, name: String, kind: Instrument, unit: String) -> Self {
        match kind {
            Instrument::Counter => Self::Counter(meter.f64_counter(name).with_unit(unit).build()),
            Instrument::Gauge => Self::Gauge(meter.f64_gauge(name).with_unit(unit).build()),
            Instrument::Histogram => {
                let seconds = unit == "s";
                let mut builder = meter.f64_histogram(name).with_unit(unit);
                if seconds {
                    builder = builder.with_boundaries(SECONDS.to_vec());
                }
                Self::Histogram(builder.build())
            }
        }
    }

    /// Records a value; `false` when the metric is not of this kind.
    fn record(&self, kind: Instrument, value: f64, attributes: &[KeyValue]) -> bool {
        match (self, kind) {
            (Self::Counter(c), Instrument::Counter) => c.add(value, attributes),
            (Self::Gauge(g), Instrument::Gauge) => g.record(value, attributes),
            (Self::Histogram(h), Instrument::Histogram) => h.record(value, attributes),
            _ => return false,
        }
        true
    }
}

impl Metrics {
    /// Records one value and returns the rules that it broke.
    pub(super) fn record(&mut self, meter: &Meter, plugin: &str, m: Measurement) -> Vec<Broken> {
        let namespace = Namespace::of(plugin);
        let (attributes, mut broken) = namespace.series(m.attributes);
        let refused = match namespace.name(&m.name) {
            Err(rule) => Some(rule),
            Ok(_) if !m.value.is_finite() => Some("the value of a metric is a finite number"),
            Ok(_) if m.value < 0.0 && m.instrument != Instrument::Gauge => {
                Some("only a gauge goes below zero")
            }
            Ok(_) if !is_unit(&m.unit) => Some("a unit has at most 63 ASCII characters"),
            Ok(name) if !self.by_name.contains_key(&name) && self.by_name.len() >= MAX_METRICS => {
                Some("a plugin has at most 32 metrics")
            }
            Ok(name) => {
                let (attributes, full) = self.series(&name, plugin, attributes);
                broken.extend(full);
                let metric = self
                    .by_name
                    .entry(name)
                    .or_insert_with_key(|n| Handle::new(meter, n.clone(), m.instrument, m.unit));
                (!metric.record(m.instrument, m.value, &attributes))
                    .then_some("a metric is always of the same kind")
            }
        };
        broken.extend(refused);
        broken
    }

    /// The attributes of the series that a value goes into: the overflow of the conventions
    /// when the plugin has too many.
    fn series(
        &mut self,
        metric: &str,
        plugin: &str,
        own: Vec<(String, Value)>,
    ) -> (Vec<KeyValue>, Option<Broken>) {
        let mut key = metric.to_owned();
        for (name, value) in &own {
            // Debug tells the text `1` from the number.
            let _ = write!(key, "\0{name}={value:?}");
        }
        let mut attributes = vec![KeyValue::new("plugin.id", plugin.to_owned())];
        if self.series.len() >= MAX_SERIES && !self.series.contains(&key) {
            attributes.push(KeyValue::new("otel.metric.overflow", true));
            let rule = "a plugin has at most 256 sets of attributes on its metrics";
            return (attributes, Some(rule));
        }
        self.series.insert(key);
        attributes.extend(own.into_iter().map(pair));
        (attributes, None)
    }
}

/// An attribute as the SDK takes it.
pub(super) fn pair((name, value): (String, Value)) -> KeyValue {
    match value {
        Value::Text(text) => KeyValue::new(name, text),
        Value::Int(n) => KeyValue::new(name, n),
        Value::Real(n) => KeyValue::new(name, n),
        Value::Bool(b) => KeyValue::new(name, b),
    }
}

fn is_unit(unit: &str) -> bool {
    unit.len() <= 63 && unit.chars().all(|c| c.is_ascii_graphic())
}

#[cfg(test)]
mod tests;
