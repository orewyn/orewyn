//! Which operations are traced.

use opentelemetry::trace::{Link, SpanKind, TraceContextExt as _, TraceId};
use opentelemetry::{Context, KeyValue};
use opentelemetry_sdk::trace::{Sampler, SamplingResult, ShouldSample};

use crate::telemetry::spans;

/// Takes every tick, since [`super::ticks::SlowTicks`] decides about it at its
/// end, a share of all other operations, and all or nothing of each.
#[derive(Debug, Clone)]
pub(super) struct Share(pub(super) f64);

impl ShouldSample for Share {
    fn should_sample(
        &self,
        parent: Option<&Context>,
        trace: TraceId,
        name: &str,
        kind: &SpanKind,
        attributes: &[KeyValue],
        links: &[Link],
    ) -> SamplingResult {
        let ours = parent.is_some_and(|cx| {
            let span = cx.span();
            // A caller over HTTP names its trace, but does not decide how much
            // is exported here.
            span.span_context().is_valid() && !span.span_context().is_remote()
        });
        let by = if ours {
            Sampler::ParentBased(Box::new(Sampler::AlwaysOff))
        } else if name == spans::TICK.name {
            Sampler::AlwaysOn
        } else {
            Sampler::TraceIdRatioBased(self.0)
        };
        by.should_sample(parent, trace, name, kind, attributes, links)
    }
}
