//! The recorder: a bounded buffer that a writer thread drains. A full buffer
//! ends the recording with one log line; it never blocks a tick.

use std::io::Write;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{SyncSender, TrySendError, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;

use crate::kernel::replay::file::{Header, ReplayError, TickRecord, write_header, write_record};

/// Ticks that wait for the writer before the recording ends.
const BUFFER_TICKS: usize = 8192;

/// Writes tick records to a sink on its own thread.
pub struct Recorder {
    tx: Option<SyncSender<TickRecord>>,
    ended: Arc<AtomicBool>,
    writer: Option<JoinHandle<()>>,
}

impl Recorder {
    /// Writes the header to `sink` and starts the writer thread.
    ///
    /// # Errors
    ///
    /// A failed header write or a thread that cannot start.
    pub fn start(
        mut sink: impl Write + Send + 'static,
        header: &Header,
    ) -> Result<Self, ReplayError> {
        write_header(&mut sink, header)?;
        let (tx, rx) = sync_channel::<TickRecord>(BUFFER_TICKS);
        let ended = Arc::new(AtomicBool::new(false));
        let flag = Arc::clone(&ended);
        let writer = crate::kernel::tick::pool::spawn_thread("orewyn-replay-writer", move || {
            while let Ok(first) = rx.recv() {
                // Write what is queued, then flush, so that the file is
                // whole up to the last tick when a crash report copies it.
                for record in std::iter::once(first).chain(rx.try_iter()) {
                    if let Err(e) = write_record(&mut sink, &record) {
                        tracing::error!(exception.message = %e, "the replay recording stopped");
                        flag.store(true, Ordering::Relaxed);
                        return;
                    }
                }
                if let Err(e) = sink.flush() {
                    tracing::error!(
                        exception.message = %e,
                        "the replay recording could not be flushed"
                    );
                }
            }
        })?;
        Ok(Self {
            tx: Some(tx),
            ended,
            writer: Some(writer),
        })
    }

    /// Queues one tick. Never blocks: when the buffer is full the recording ends.
    pub fn send(&self, record: TickRecord) {
        if self.ended.load(Ordering::Relaxed) {
            return;
        }
        let Some(tx) = &self.tx else { return };
        match tx.try_send(record) {
            Ok(()) => {}
            Err(TrySendError::Full(_)) => {
                if !self.ended.swap(true, Ordering::Relaxed) {
                    tracing::error!(
                        "the replay writer cannot keep up; the recording ends here so that no tick waits"
                    );
                }
            }
            Err(TrySendError::Disconnected(_)) => self.ended.store(true, Ordering::Relaxed),
        }
    }

    /// Whether the recording stopped early.
    #[must_use]
    pub fn ended(&self) -> bool {
        self.ended.load(Ordering::Relaxed)
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        // Closing the channel lets the writer drain what is queued and flush.
        self.tx = None;
        if let Some(w) = self.writer.take() {
            let _ = w.join();
        }
    }
}

/// A request to record, before the plugin packages are known. The host adds
/// their digests to the header and opens the [`Recorder`].
pub struct RecordingRequest {
    /// Where the records go.
    pub sink: Box<dyn Write + Send>,
    /// The header without the package digests.
    pub header: Header,
}

impl RecordingRequest {
    /// Writes the header with the package digests and starts recording.
    ///
    /// # Errors
    ///
    /// A failed header write.
    pub fn open(
        mut self,
        packages: &std::collections::BTreeMap<String, u64>,
    ) -> Result<crate::kernel::Recording, ReplayError> {
        self.header.packages.clone_from(packages);
        let full = self.header.full;
        let recorder = Recorder::start(self.sink, &self.header)?;
        Ok(crate::kernel::Recording { recorder, full })
    }
}

/// A recording kept in memory, for tests that write it to disk on failure.
#[derive(Debug, Clone, Default)]
pub struct MemorySink {
    bytes: Arc<Mutex<Vec<u8>>>,
}

impl MemorySink {
    /// An empty sink.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// A writer that appends to this sink.
    #[must_use]
    pub fn writer(&self) -> impl Write + Send + 'static {
        SinkWriter(Arc::clone(&self.bytes))
    }

    /// What was written so far. Complete once the kernel has shut down.
    #[must_use]
    pub fn bytes(&self) -> Vec<u8> {
        self.bytes.lock().map(|b| b.clone()).unwrap_or_default()
    }
}

struct SinkWriter(Arc<Mutex<Vec<u8>>>);

impl Write for SinkWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0
            .lock()
            .map_err(|_| std::io::Error::other("the sink is poisoned"))?
            .extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}
