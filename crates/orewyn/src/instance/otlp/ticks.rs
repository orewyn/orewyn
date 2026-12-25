//! Which ticks are exported: 20 traces a second that are almost all alike
//! would bury the rest, so a tick goes out whole when it was slow, and not at
//! all otherwise.

use std::collections::BTreeMap;
use std::sync::{Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use opentelemetry::Context;
use opentelemetry::trace::{Span as _, SpanId};
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::error::OTelSdkResult;
use opentelemetry_sdk::trace::{Span, SpanData, SpanProcessor};

use crate::telemetry::spans;

/// The most spans of one tick that are kept. More say nothing new.
const MAX_SPANS: usize = 2048;

/// Holds the spans of each tick back until it is over, and hands them to
/// `next` when it took at least `slow`. Everything else passes at once.
#[derive(Debug)]
pub(super) struct SlowTicks<P> {
    next: P,
    slow: Duration,
    /// The spans that ended, by the tick that runs.
    running: Mutex<BTreeMap<[u8; 16], Vec<SpanData>>>,
}

impl<P> SlowTicks<P> {
    pub(super) fn new(next: P, slow: Duration) -> Self {
        Self {
            next,
            slow,
            running: Mutex::default(),
        }
    }

    fn running(&self) -> MutexGuard<'_, BTreeMap<[u8; 16], Vec<SpanData>>> {
        self.running.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Gives back what `span` releases.
    fn ended(&self, span: SpanData) -> Vec<SpanData> {
        let trace = span.span_context.trace_id().to_bytes();
        let root = span.parent_span_id == SpanId::INVALID;
        let mut running = self.running();
        let Some(tick) = running.get_mut(&trace) else {
            return vec![span];
        };
        if !root {
            if tick.len() < MAX_SPANS {
                tick.push(span);
            }
            return Vec::new();
        }
        let mut tick = running.remove(&trace).unwrap_or_default();
        let took = span.end_time.duration_since(span.start_time);
        if took.unwrap_or_default() < self.slow {
            return Vec::new();
        }
        tick.push(span);
        tick
    }
}

impl<P: SpanProcessor> SpanProcessor for SlowTicks<P> {
    fn on_start(&self, span: &mut Span, cx: &Context) {
        let tick = span
            .exported_data()
            .is_some_and(|s| s.name == spans::TICK.name && s.parent_span_id == SpanId::INVALID);
        if tick {
            let trace = span.span_context().trace_id().to_bytes();
            self.running().insert(trace, Vec::new());
        }
        self.next.on_start(span, cx);
    }

    fn on_end(&self, span: SpanData) {
        for span in self.ended(span) {
            self.next.on_end(span);
        }
    }

    fn force_flush(&self) -> OTelSdkResult {
        self.next.force_flush()
    }

    fn shutdown_with_timeout(&self, timeout: Duration) -> OTelSdkResult {
        self.next.shutdown_with_timeout(timeout)
    }

    fn set_resource(&mut self, resource: &Resource) {
        self.next.set_resource(resource);
    }
}
