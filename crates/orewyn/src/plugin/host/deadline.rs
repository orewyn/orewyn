//! The deadline of one call into a copy.

use std::sync::Arc;
use std::time::Instant;

use wasmtime::Store;

use crate::plugin::host::clock::Running;
use crate::plugin::host::copy::Shared;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::shared_cache::SharedCache;
use crate::plugin::host::telemetry::EndSpans;

pub(crate) fn millis(d: std::time::Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX).max(1)
}

/// Starts the clock of a call: the soft deadline first. When the result is dropped, the clock
/// stops, and the spans that the call left open and its claims end.
pub(crate) fn arm(store: &mut Store<Ctx>, shared: &Shared) -> (Running, EndSpans, EndClaims) {
    let running = shared.clock.run();
    let soft = millis(shared.limits.soft_deadline);
    let data = store.data_mut();
    data.overrun = false;
    #[allow(
        clippy::disallowed_methods,
        reason = "bounds a wait for a cached value, which decides no output"
    )]
    {
        data.started = Instant::now();
    }
    let claims = EndClaims(Arc::clone(&data.shared.cache), data.holder);
    store.set_epoch_deadline(soft);
    let spans = EndSpans(store.data().spans.clone());
    (running, spans, claims)
}

/// Ends the claims of the shared cache that a call leaves, however it ends.
pub(crate) struct EndClaims(Arc<SharedCache>, u64);

impl Drop for EndClaims {
    fn drop(&mut self) {
        self.0.release(self.1);
    }
}
