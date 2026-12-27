//! The metrics of an instance, in one list. The instruments are built from it
//! and `cargo xtask docs` documents it, so the two cannot drift
//! ([telemetry](../../../../docs/design/telemetry.md#metrics)).

mod list;

pub use list::*;

/// How the value of a metric behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    /// A total that only grows.
    Counter,
    /// How many there are now.
    UpDownCounter,
    /// A level that cannot be added up over instances.
    Gauge,
    /// Observations counted into buckets.
    Histogram,
}

impl Instrument {
    /// The name that OpenTelemetry gives it.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Counter => "counter",
            Self::UpDownCounter => "updowncounter",
            Self::Gauge => "gauge",
            Self::Histogram => "histogram",
        }
    }
}

/// One metric.
#[derive(Debug, Clone, Copy)]
pub struct Metric {
    /// The full name.
    pub name: &'static str,
    /// How the value behaves.
    pub instrument: Instrument,
    /// The unit, in UCUM.
    pub unit: &'static str,
    /// The attributes that tell its series apart.
    pub attributes: &'static [&'static str],
    /// Upper bounds of the buckets of a histogram.
    pub bounds: &'static [f64],
    /// What it counts.
    pub about: &'static str,
}

impl Metric {
    /// The name on the Prometheus endpoint, where the exporter adds the unit and `_total`.
    #[must_use]
    pub fn prometheus_name(&self) -> String {
        let unit = match self.unit {
            "s" => "_seconds",
            "By" => "_bytes",
            _ => "",
        };
        let total = if self.instrument == Instrument::Counter {
            "_total"
        } else {
            ""
        };
        format!("{}{unit}{total}", self.name.replace('.', "_"))
    }

    pub(super) const fn by(self, attributes: &'static [&'static str]) -> Self {
        Self { attributes, ..self }
    }

    pub(super) const fn within(self, bounds: &'static [f64]) -> Self {
        Self { bounds, ..self }
    }
}

const fn metric(
    name: &'static str,
    instrument: Instrument,
    unit: &'static str,
    about: &'static str,
) -> Metric {
    Metric {
        name,
        instrument,
        unit,
        attributes: &[],
        bounds: &[],
        about,
    }
}

#[cfg(test)]
mod tests;
