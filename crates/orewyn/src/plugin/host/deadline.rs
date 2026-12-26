//! The deadline of one call into a copy.

use wasmtime::Store;

use crate::kernel::Reading;
use crate::plugin::host::clock::Running;
use crate::plugin::host::copy::Shared;
use crate::plugin::host::ctx::Ctx;
use crate::plugin::host::telemetry::EndSpans;

pub(crate) fn millis(d: std::time::Duration) -> u64 {
    u64::try_from(d.as_millis()).unwrap_or(u64::MAX).max(1)
}

/// Starts the clock of a call: the soft deadline first. When the result is dropped, the clock
/// stops, the spans that the call left open end and the view that it read is let go.
pub(crate) fn arm(store: &mut Store<Ctx>, shared: &Shared) -> (Running, EndSpans, EndReading) {
    let running = shared.clock.run();
    let soft = millis(shared.limits.soft_deadline);
    let data = store.data_mut();
    data.overrun = false;
    store.set_epoch_deadline(soft);
    let spans = EndSpans(store.data().spans.clone());
    let reading = store.data().reading.clone();
    reading.end();
    (running, spans, EndReading(reading))
}

/// Lets go of the view of a call when it ends, so that an old view is freed.
pub(crate) struct EndReading(Reading);

impl Drop for EndReading {
    fn drop(&mut self) {
        self.0.end();
    }
}
