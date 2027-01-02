//! The log thread: it writes, cleans and hands on each line, once for each form
//! that the outputs need, so that no thread that logs waits for a disk or a
//! terminal
//! ([ADR-3864](../../../docs/adr/ADR-3864-a-log-thread-behind-a-bounded-queue.md)).
//!
//! `ponytail:` one thread writes every output, the files first. A terminal that
//! takes nothing holds up the files as well. Upgrade path: a queue and a thread
//! for each output.

use std::io;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use tracing::{Event, Subscriber};
use tracing_subscriber::Layer;
use tracing_subscriber::layer::Context;

use super::logfmt::Record;
use super::queue::{LIMIT, Queue, ROOM};
use crate::instance::redact;

/// The longest that a stop or a crash waits for the lines that are queued.
const FLUSH_TIMEOUT: Duration = Duration::from_secs(5);

/// The queue of the log of this process, once it is started.
static QUEUE: OnceLock<Arc<Queue>> = OnceLock::new();

/// Takes one whole line.
pub(super) type Sink = Box<dyn FnMut(&[u8]) + Send>;

/// One place that lines go to.
pub(super) struct Output {
    /// Whether it gets colours.
    pub(super) ansi: bool,
    pub(super) write: Sink,
}

/// Writes `record` to each output, made and cleaned once for each form.
fn write(record: &Record, outputs: &mut [Output], addresses: bool) {
    let mut forms: [Option<String>; 2] = [None, None];
    for output in outputs {
        let [plain, painted] = &mut forms;
        let form = if output.ansi { painted } else { plain };
        let line = form.get_or_insert_with(|| redact::line(&record.line(output.ansi), addresses));
        (output.write)(line.as_bytes());
    }
}

/// The layer that hands each line to the log thread.
pub(super) struct Enqueue(Arc<Queue>);

impl<S: Subscriber> Layer<S> for Enqueue {
    fn on_event(&self, event: &Event<'_>, _: Context<'_, S>) {
        self.0.push(Record::of(event));
    }
}

/// Starts a thread that writes what `queue` gets to `outputs`.
fn thread(queue: Arc<Queue>, mut outputs: Vec<Output>, addresses: bool) -> io::Result<Enqueue> {
    let lines = Arc::clone(&queue);
    crate::kernel::spawn_thread("orewyn-log", move || {
        lines.drain(|record| write(record, &mut outputs, addresses));
    })?;
    Ok(Enqueue(queue))
}

/// Starts the log thread of this process. `addresses` leaves player addresses
/// in the lines.
pub(super) fn start(outputs: Vec<Output>, addresses: bool) -> io::Result<Enqueue> {
    let queue = Arc::new(Queue::new(ROOM, LIMIT));
    let layer = thread(Arc::clone(&queue), outputs, addresses)?;
    // A second start fails later, so the first queue is the one in use.
    let _ = QUEUE.set(queue);
    Ok(layer)
}

/// Waits until the lines logged so far are on the outputs, for a few seconds
/// at most. Call it before the process ends or writes to standard output itself.
pub fn flush() {
    flush_within(FLUSH_TIMEOUT);
}

/// [`flush`] for a caller that the tick may be waiting for.
pub(crate) fn flush_within(timeout: Duration) {
    if let Some(queue) = QUEUE.get() {
        queue.flush(timeout);
    }
}

/// Writes the queued lines when it is dropped, at the end of `main`.
#[must_use = "dropping it flushes the log, so hold it until the process ends"]
#[derive(Debug)]
pub struct FlushOnDrop;

impl Drop for FlushOnDrop {
    fn drop(&mut self) {
        flush();
    }
}

#[cfg(test)]
pub(super) mod tests;
