//! The deadline of one call into a copy.

use wasmtime::Store;

use crate::plugin::host::clock::Running;
use crate::plugin::host::copy::Shared;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::telemetry::EndSpans;

pub(crate) fn millis(d: std::time::Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX).max(1)
}

/// Starts the clock of a call: the soft deadline first. When the result is dropped, the clock
/// stops and the spans that the call left open end.
pub(crate) fn arm(store: &mut Store<Ctx>, shared: &Shared) -> (Running, EndSpans) {
    let running = shared.clock.run();
    let soft = millis(shared.limits.soft_deadline);
    let data = store.data_mut();
    data.overrun = false;
    data.queued = 0;
    data.deadline_at = data.ticks.load(std::sync::atomic::Ordering::Relaxed) + soft;
    store.set_epoch_deadline(soft);
    let spans = EndSpans(store.data().spans.clone());
    (running, spans)
}
