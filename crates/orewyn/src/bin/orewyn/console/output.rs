//! Where the log goes: standard output, or above the prompt while the line
//! editor runs.

use std::io::{self, Write};
use std::sync::mpsc::{Receiver, SyncSender, sync_channel};
use std::sync::{Mutex, PoisonError};
use std::time::Duration;

use rustyline::ExternalPrinter;
use tracing_subscriber::fmt::MakeWriter;

/// Log lines that may wait for the terminal before a writer waits too.
const QUEUE: usize = 1024;
/// Time for the waiting lines to be written when the console closes.
const DRAIN_TIMEOUT: Duration = Duration::from_secs(1);

static PROMPT: Mutex<Option<SyncSender<String>>> = Mutex::new(None);

fn prompt() -> Option<SyncSender<String>> {
    PROMPT
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .clone()
}

fn set_prompt(to: Option<SyncSender<String>>) {
    *PROMPT.lock().unwrap_or_else(PoisonError::into_inner) = to;
}

/// The log output of the binary.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Output;

impl<'a> MakeWriter<'a> for Output {
    type Writer = Self;

    fn make_writer(&'a self) -> Self {
        Self
    }
}

impl Write for Output {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let line = String::from_utf8_lossy(buf).into_owned();
        match prompt().map(|to| to.send(line)) {
            Some(Ok(())) => {}
            Some(Err(_)) | None => io::stdout().write_all(buf)?,
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        io::stdout().flush()
    }
}

/// Sends the log above the prompt until it is dropped.
pub(super) struct Printing {
    done: Receiver<()>,
}

impl Printing {
    /// The editor takes one line at a time, and none while it answers a Tab,
    /// which needs the kernel. A thread of its own waits for it, so that the
    /// kernel never does.
    pub(super) fn start(mut printer: impl ExternalPrinter + Send + 'static) -> Self {
        let (to, lines) = sync_channel::<String>(QUEUE);
        let (finished, done) = sync_channel(1);
        std::thread::spawn(move || {
            for line in lines {
                if printer.print(line).is_err() {
                    break;
                }
            }
            let _ = finished.send(());
        });
        set_prompt(Some(to));
        Self { done }
    }
}

impl Drop for Printing {
    fn drop(&mut self) {
        set_prompt(None);
        // A terminal that takes nothing must not hold up the shutdown.
        let _ = self.done.recv_timeout(DRAIN_TIMEOUT);
    }
}
