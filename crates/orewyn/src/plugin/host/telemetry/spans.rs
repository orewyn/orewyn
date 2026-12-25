//! The spans that a call has open. They end with the call at the latest, so that a plugin
//! cannot hold a trace back.

use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

use orewyn_shared::world::telemetry::Value;
use tracing::Span;
use tracing::field::Empty;
use tracing_opentelemetry::OpenTelemetrySpanExt as _;

use super::Broken;
use super::metrics::pair;
use crate::telemetry::spans;

/// Most spans that one call has open.
const MAX_OPEN: usize = 32;

/// The open spans of the call that a copy runs, the innermost last.
#[derive(Clone, Default)]
pub struct OpenSpans(Arc<Mutex<Stack>>);

#[derive(Default)]
struct Stack {
    /// The number of the last span. It goes on over calls, so that a late end hits nothing.
    last: u32,
    open: Vec<(u32, Span)>,
}

impl OpenSpans {
    fn stack(&self) -> MutexGuard<'_, Stack> {
        self.0.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Runs `work` in the innermost open span.
    pub(super) fn within<T>(&self, work: impl FnOnce() -> T) -> T {
        let innermost = self.stack().open.last().map(|(_, span)| span.clone());
        innermost.unwrap_or_else(Span::none).in_scope(work)
    }

    /// Starts a span with its full name in the innermost open one.
    pub(super) fn start(
        &self,
        plugin: &str,
        name: &str,
        own: Vec<(String, Value)>,
    ) -> Result<u32, Broken> {
        if self.stack().open.len() >= MAX_OPEN {
            return Err("a call has at most 32 open spans");
        }
        let span = self.within(|| {
            tracing::info_span!(
                "plugin.operation",
                otel.name = name,
                otel.status_code = Empty,
                plugin.id = plugin,
                error.type = Empty,
            )
        });
        describe(&span, own);
        let mut stack = self.stack();
        // Zero stands for a span that is not recorded.
        stack.last = stack.last.checked_add(1).unwrap_or(1);
        let id = stack.last;
        stack.open.push((id, span));
        Ok(id)
    }

    /// Ends a span if it is open.
    pub(super) fn end(&self, id: u32, error: Option<&str>, own: Vec<(String, Value)>) {
        let mut stack = self.stack();
        let Some(at) = stack.open.iter().position(|(open, _)| *open == id) else {
            return;
        };
        let (_, span) = stack.open.remove(at);
        drop(stack);
        describe(&span, own);
        spans::failed(&span, error);
    }
}

fn describe(span: &Span, own: Vec<(String, Value)>) {
    for attribute in own {
        let pair = pair(attribute);
        span.set_attribute(pair.key, pair.value);
    }
}

/// Ends what is still open when it is dropped, with the call.
pub(crate) struct EndSpans(pub(crate) OpenSpans);

impl Drop for EndSpans {
    fn drop(&mut self) {
        let left = std::mem::take(&mut self.0.stack().open);
        // Innermost first.
        left.into_iter().rev().for_each(drop);
    }
}
