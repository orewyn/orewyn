//! The bytes of `host:telemetry`: the attributes and the measurements that a plugin hands to
//! the host ([ADR-0545](../../../../docs/adr/ADR-0545-plugins-record-telemetry-through-the-host.md)).

use alloc::string::String;
use core::fmt;

use alloc::vec::Vec;

use super::db::Wire;

/// The value of an attribute.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    /// Text.
    Text(String),
    /// A whole number.
    Int(i64),
    /// A number.
    Real(f64),
    /// Yes or no.
    Bool(bool),
}

impl fmt::Display for Value {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Text(text) => f.write_str(text),
            Self::Int(n) => n.fmt(f),
            Self::Real(n) => n.fmt(f),
            Self::Bool(b) => b.fmt(f),
        }
    }
}

/// What tells one line, series or span from another.
#[derive(Debug, Clone, PartialEq)]
pub struct Attribute {
    /// The name, without the namespace of the plugin.
    pub name: String,
    /// The value.
    pub value: Value,
}

/// How the value of a metric behaves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Instrument {
    /// A total that only grows.
    Counter,
    /// A level that goes up and down.
    Gauge,
    /// Observations counted into buckets.
    Histogram,
}

/// One value of a metric.
#[derive(Debug, Clone, PartialEq)]
pub struct Measurement {
    /// The name, without the namespace of the plugin.
    pub name: String,
    /// How the values add up.
    pub instrument: Instrument,
    /// The unit, in UCUM: `s`, `By`, `{round}`.
    pub unit: String,
    /// The value.
    pub value: f64,
    /// The series that it belongs to.
    pub attributes: Vec<Attribute>,
}

impl Wire for Value {
    fn put(&self, out: &mut Vec<u8>) {
        match self {
            Self::Text(text) => {
                out.push(0);
                text.put(out);
            }
            Self::Int(n) => {
                out.push(1);
                n.put(out);
            }
            Self::Real(n) => {
                out.push(2);
                n.put(out);
            }
            Self::Bool(b) => out.extend([3, u8::from(*b)]),
        }
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(match u8::take(input)? {
            0 => Self::Text(String::take(input)?),
            1 => Self::Int(i64::take(input)?),
            2 => Self::Real(f64::take(input)?),
            3 => Self::Bool(u8::take(input)? != 0),
            _ => return None,
        })
    }
}

impl Wire for Attribute {
    fn put(&self, out: &mut Vec<u8>) {
        self.name.put(out);
        self.value.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            name: String::take(input)?,
            value: Value::take(input)?,
        })
    }
}

impl Wire for Measurement {
    fn put(&self, out: &mut Vec<u8>) {
        self.name.put(out);
        out.push(self.instrument as u8);
        self.unit.put(out);
        self.value.put(out);
        self.attributes.put(out);
    }

    fn take(input: &mut &[u8]) -> Option<Self> {
        Some(Self {
            name: String::take(input)?,
            instrument: match u8::take(input)? {
                0 => Instrument::Counter,
                1 => Instrument::Gauge,
                2 => Instrument::Histogram,
                _ => return None,
            },
            unit: String::take(input)?,
            value: f64::take(input)?,
            attributes: Vec::take(input)?,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::db::{decode, encode};

    #[test]
    fn a_measurement_survives_its_bytes_and_a_cut_does_not_pass() {
        let attribute = |name: &str, value| Attribute {
            name: name.into(),
            value,
        };
        let measurement = Measurement {
            name: "rounds".into(),
            instrument: Instrument::Histogram,
            unit: "{round}".into(),
            value: 1.5,
            attributes: alloc::vec![
                attribute("mode", Value::Text("solo".into())),
                attribute("size", Value::Int(-3)),
                attribute("share", Value::Real(0.25)),
                attribute("ranked", Value::Bool(true)),
            ],
        };
        let bytes = encode(&measurement);
        assert_eq!(decode(&bytes), Some(measurement));
        assert_eq!(decode::<Measurement>(&bytes[..bytes.len() - 1]), None);
    }
}
