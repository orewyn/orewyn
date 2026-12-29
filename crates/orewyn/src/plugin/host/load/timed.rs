//! How long the start of one plugin took.

use crate::plugin::Manifest;
use crate::plugin::logs::{self, Held};

use super::Started;

/// Runs the start of one plugin in its span, logs how long it took, and keeps back what it
/// logs until its turn.
pub(super) fn timed(
    span: &tracing::Span,
    manifest: &Manifest,
    start: impl FnOnce() -> Started,
) -> (Started, Held) {
    logs::held(|| {
        let _load = span.enter();
        #[allow(
            clippy::disallowed_methods,
            reason = "tells how long a start took, which decides no output"
        )]
        let from = std::time::Instant::now();
        let started = start();
        if started.is_ok() {
            let (plugin, secs) = (manifest.id.clone(), from.elapsed().as_secs_f64());
            logs::in_turn(move || {
                tracing::info!(
                    plugin.id = %plugin,
                    minecraft.operation.duration = secs,
                    "the plugin started"
                );
            });
        }
        started
    })
}
