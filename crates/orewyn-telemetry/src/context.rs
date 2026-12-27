//! The W3C trace context that one instance hands to another over the link, so
//! that the trace of a login goes on there
//! ([ADR-0544](../../../docs/adr/ADR-0544-the-link-carries-the-trace-context.md)).

use tracing::Span;

/// The `traceparent` of `span`, or `None` when its trace is not exported.
#[cfg(feature = "propagation")]
#[must_use]
pub fn of(span: &Span) -> Option<String> {
    use hyper::header::HeaderMap;
    use opentelemetry::propagation::TextMapPropagator as _;
    use opentelemetry_http::HeaderInjector;
    use opentelemetry_sdk::propagation::TraceContextPropagator;
    use tracing_opentelemetry::OpenTelemetrySpanExt as _;

    let mut carrier = HeaderMap::new();
    let mut injector = HeaderInjector(&mut carrier);
    TraceContextPropagator::new().inject_context(&span.context(), &mut injector);
    let traceparent = carrier.get("traceparent")?.to_str().ok()?;
    Some(traceparent.to_owned())
}

/// Without a running instance nothing is traced.
#[cfg(not(feature = "propagation"))]
#[must_use]
pub const fn of(_: &Span) -> Option<String> {
    None
}

/// Puts `span` into the trace of `traceparent`. Anything that is none leaves it
/// the root of its own trace.
#[cfg(feature = "propagation")]
pub fn follow(span: &Span, traceparent: Option<&str>) {
    use hyper::header::{HeaderMap, HeaderName, HeaderValue};
    use opentelemetry::propagation::TextMapPropagator as _;
    use opentelemetry_http::HeaderExtractor;
    use opentelemetry_sdk::propagation::TraceContextPropagator;
    use tracing_opentelemetry::OpenTelemetrySpanExt as _;

    let Some(value) = traceparent.and_then(|t| HeaderValue::from_str(t).ok()) else {
        return;
    };
    let carrier = HeaderMap::from_iter([(HeaderName::from_static("traceparent"), value)]);
    let caller = TraceContextPropagator::new()
        .extract_with_context(&opentelemetry::Context::new(), &HeaderExtractor(&carrier));
    // Fails only without an exporter, where there is no trace to go on.
    let _ = span.set_parent(caller);
}
