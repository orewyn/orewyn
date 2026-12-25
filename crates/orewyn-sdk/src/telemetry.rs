//! What a plugin tells about itself: a [`Logger`], a [`Meter`] and a [`Tracer`]. Needs the
//! permission `host:telemetry/write`.
//!
//! All three may be used in any handler, also in one that decides and in a job. They never fail
//! and do not say whether anybody listens: the admin of the instance turns metrics and traces
//! on. What breaks a rule is left out, and the instance log says so once.
//!
//! Names are lower case words with `.` and `_`. The host puts the plugin's namespace before
//! them, so `rounds` of `acme:arena` is `acme.arena.rounds`. An attribute that the instance uses
//! too keeps its name: `minecraft.world.id`, `user.id`, `error.type`
//! ([the list](https://github.com/orewyn/orewyn/blob/main/docs/reference/telemetry.md)).
//!
//! ```
//! use orewyn::prelude::*;
//!
//! fn start_round(ctx: &mut Ctx, world: &str, players: u32) {
//!     let mut span = ctx.tracer().span("round.start", &[("minecraft.world.id", world.into())]);
//!     ctx.logger().info("a round starts", &[("players", players.into())]);
//!     ctx.meter().counter("rounds", "{round}").add(1.0, &[("mode", "solo".into())]);
//!     if players == 0 {
//!         span.fail("no_players");
//!     }
//! } // the span ends here
//! # let _ = start_round;
//! ```

mod attributes;

use alloc::vec::Vec;

use orewyn_shared::world::db::encode;
use orewyn_shared::world::telemetry::{Attribute, Instrument, Measurement};

use attributes::list;
pub use attributes::{AttributeValue, Attributes};

use crate::commands::Level;
use crate::ctx::Ctx;
use crate::world::host::telemetry::write as host;

impl Ctx {
    /// Writes lines with attributes to the instance log.
    #[must_use]
    pub const fn logger(&self) -> Logger {
        Logger(())
    }

    /// Records metrics.
    #[must_use]
    pub const fn meter(&self) -> Meter {
        Meter(())
    }

    /// Records spans, the parts of a trace.
    #[must_use]
    pub const fn tracer(&self) -> Tracer {
        Tracer(())
    }
}

/// Writes lines to the instance log at once, in the innermost open [`Span`].
///
/// `ctx.info` writes a line without attributes when the call is over, and loses it when the
/// call traps.
#[derive(Debug, Clone, Copy)]
pub struct Logger(());

impl Logger {
    /// Writes a line. The message is always the same text; what varies is an attribute.
    pub fn log(self, level: Level, message: &str, attributes: Attributes<'_>) {
        // It fails only for bytes that `encode` does not make.
        let _ = host::log(level as u8, message, &encode(&list(attributes)));
    }

    /// Writes detail for debugging.
    pub fn debug(self, message: &str, attributes: Attributes<'_>) {
        self.log(Level::Debug, message, attributes);
    }

    /// Writes normal news.
    pub fn info(self, message: &str, attributes: Attributes<'_>) {
        self.log(Level::Info, message, attributes);
    }

    /// Writes that something is wrong, but the plugin goes on.
    pub fn warn(self, message: &str, attributes: Attributes<'_>) {
        self.log(Level::Warn, message, attributes);
    }

    /// Writes that something failed.
    pub fn error(self, message: &str, attributes: Attributes<'_>) {
        self.log(Level::Error, message, attributes);
    }
}

/// Makes metrics. `unit` is a UCUM unit: `s`, `By`, or what is counted, as in `{round}`.
///
/// A plugin has at most 32 metrics, and at most 256 sets of attributes on them. Every set is a
/// series that is kept for as long as the instance runs, so never put a player, a position or
/// a message on a metric.
#[derive(Debug, Clone, Copy)]
pub struct Meter(());

impl Meter {
    /// A total that only grows.
    #[must_use]
    pub const fn counter<'a>(self, name: &'a str, unit: &'a str) -> Counter<'a> {
        Counter(Metric { name, unit })
    }

    /// A level that goes up and down.
    #[must_use]
    pub const fn gauge<'a>(self, name: &'a str, unit: &'a str) -> Gauge<'a> {
        Gauge(Metric { name, unit })
    }

    /// Values that are counted into buckets, such as durations in `s`.
    #[must_use]
    pub const fn histogram<'a>(self, name: &'a str, unit: &'a str) -> Histogram<'a> {
        Histogram(Metric { name, unit })
    }
}

#[derive(Debug, Clone, Copy)]
struct Metric<'a> {
    name: &'a str,
    unit: &'a str,
}

impl Metric<'_> {
    fn measure(self, instrument: Instrument, value: f64, attributes: Attributes<'_>) {
        // It fails only for bytes that `encode` does not make.
        let _ = host::measure(&encode(&Measurement {
            name: self.name.into(),
            instrument,
            unit: self.unit.into(),
            value,
            attributes: list(attributes),
        }));
    }
}

/// A total that only grows ([`Meter::counter`]).
#[derive(Debug, Clone, Copy)]
pub struct Counter<'a>(Metric<'a>);

impl Counter<'_> {
    /// Adds `value`, which is not below zero.
    pub fn add(self, value: f64, attributes: Attributes<'_>) {
        self.0.measure(Instrument::Counter, value, attributes);
    }
}

/// A level that goes up and down ([`Meter::gauge`]).
#[derive(Debug, Clone, Copy)]
pub struct Gauge<'a>(Metric<'a>);

impl Gauge<'_> {
    /// Says what the level is now.
    pub fn set(self, value: f64, attributes: Attributes<'_>) {
        self.0.measure(Instrument::Gauge, value, attributes);
    }
}

/// Values that are counted into buckets ([`Meter::histogram`]).
#[derive(Debug, Clone, Copy)]
pub struct Histogram<'a>(Metric<'a>);

impl Histogram<'_> {
    /// Counts one value, which is not below zero.
    pub fn record(self, value: f64, attributes: Attributes<'_>) {
        self.0.measure(Instrument::Histogram, value, attributes);
    }
}

/// Starts spans.
#[derive(Debug, Clone, Copy)]
pub struct Tracer(());

impl Tracer {
    /// Starts a span in the innermost open one. It ends when it is dropped, and with the call
    /// at the latest.
    ///
    /// The host measures its time. A plugin's span lies in the span of its call, and a tick is
    /// exported only when it was slow (`otlp.slow-tick-ms`); a span of a job is always
    /// exported, if traces are on and the trace is sampled.
    #[must_use = "a span ends when it is dropped"]
    pub fn span(self, name: &str, attributes: Attributes<'_>) -> Span {
        Span {
            id: host::open_span(name, &encode(&list(attributes))).unwrap_or(0),
            error: "",
            attributes: Vec::new(),
        }
    }
}

/// An operation that runs until this is dropped.
#[derive(Debug)]
pub struct Span {
    id: u32,
    error: &'static str,
    attributes: Vec<Attribute>,
}

impl Span {
    /// Adds an attribute that was not known at the start.
    pub fn set(&mut self, name: &str, value: impl Into<AttributeValue>) {
        self.attributes.push(Attribute {
            name: name.into(),
            value: value.into().0,
        });
    }

    /// Marks the operation as failed. `error` is a class from a small set, such as `no_map`,
    /// and not a message.
    pub const fn fail(&mut self, error: &'static str) {
        self.error = error;
    }

    /// Ends the operation now.
    pub fn end(self) {}
}

impl Drop for Span {
    fn drop(&mut self) {
        // A span that is not open is ignored.
        let _ = host::close_span(self.id, self.error, &encode(&self.attributes));
    }
}
