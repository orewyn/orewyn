//! What plugins record about themselves
//! ([ADR-0545](../../../../../docs/adr/ADR-0545-plugins-record-telemetry-through-the-host.md)).
//! Nothing here tells a plugin whether anybody listens: a replay would differ.

mod metrics;
mod names;
mod spans;

use std::collections::{BTreeMap, BTreeSet};
use std::sync::{Mutex, MutexGuard, PoisonError};

use opentelemetry::metrics::Meter;
use orewyn_shared::world::telemetry::{Attribute, Measurement};

use crate::plugin::logs::{self, OwnAttributes};
use crate::telemetry::Instruments;

use metrics::Metrics;
use names::Namespace;
pub(crate) use spans::{EndSpans, OpenSpans};

/// A rule that a plugin broke, as the log says it.
type Broken = &'static str;

/// The telemetry of every plugin of an instance. The default records no metrics.
#[derive(Default)]
pub struct PluginTelemetry {
    /// Absent when metrics are off.
    meter: Option<Meter>,
    // ponytail: one lock for all plugins; one for each when a profile shows waiting.
    plugins: Mutex<BTreeMap<String, Kept>>,
}

/// What is kept for one plugin, over all its copies and reloads.
#[derive(Default)]
struct Kept {
    metrics: Metrics,
    /// The rules that the log has named.
    told: BTreeSet<Broken>,
}

impl PluginTelemetry {
    /// Records into the meter that the instruments of the instance come from.
    #[must_use]
    pub fn new(instruments: &Instruments) -> Self {
        Self {
            meter: instruments.meter().cloned(),
            plugins: Mutex::default(),
        }
    }

    fn plugins(&self) -> MutexGuard<'_, BTreeMap<String, Kept>> {
        self.plugins.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Says once for each plugin and rule what was left out.
    fn tell(&self, plugin: &str, broken: impl IntoIterator<Item = Broken>) {
        for rule in broken {
            let new = self
                .plugins()
                .entry(plugin.to_owned())
                .or_default()
                .told
                .insert(rule);
            if new {
                tracing::warn!(plugin.id = %plugin, "telemetry of the plugin is left out: {rule}");
            }
        }
    }

    /// Writes a line to the log, in the innermost open span.
    pub(crate) fn log(
        &self,
        plugin: &str,
        open: &OpenSpans,
        level: u8,
        message: &str,
        own: Vec<Attribute>,
    ) {
        let (own, broken) = Namespace::of(plugin).attributes(own);
        open.within(|| logs::with(plugin, level, message, &OwnAttributes(own)));
        self.tell(plugin, broken);
    }

    /// Records one value of a metric.
    pub(crate) fn measure(&self, plugin: &str, measurement: Measurement) {
        let Some(meter) = &self.meter else {
            return;
        };
        let recorded = self
            .plugins()
            .entry(plugin.to_owned())
            .or_default()
            .metrics
            .record(meter, plugin, measurement);
        self.tell(plugin, recorded);
    }

    /// Starts a span and returns its number.
    pub(crate) fn open(
        &self,
        plugin: &str,
        open: &OpenSpans,
        name: &str,
        own: Vec<Attribute>,
    ) -> u32 {
        let namespace = Namespace::of(plugin);
        let (own, mut broken) = namespace.attributes(own);
        let id = match namespace.name(name) {
            Ok(name) => open.start(plugin, &name, own),
            Err(rule) => Err(rule),
        };
        broken.extend(id.err());
        self.tell(plugin, broken);
        id.unwrap_or(0)
    }

    /// Ends a span. `error` is the class of a failure, or empty.
    pub(crate) fn close(
        &self,
        plugin: &str,
        open: &OpenSpans,
        id: u32,
        error: &str,
        own: Vec<Attribute>,
    ) {
        let (own, broken) = Namespace::of(plugin).attributes(own);
        open.end(id, names::class(error), own);
        self.tell(plugin, broken);
    }
}
