//! The Prometheus text format, version 0.0.4.

use prometheus::{Registry, TextEncoder};

/// The whole answer of the endpoint. It asks every instrument for its value.
pub(super) fn render(registry: &Registry) -> prometheus::Result<String> {
    TextEncoder::new().encode_to_string(&registry.gather())
}
