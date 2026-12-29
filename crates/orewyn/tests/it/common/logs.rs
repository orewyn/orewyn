//! The instance log, captured, for tests that check a log line.

use std::io::Write;
use std::sync::{Arc, Mutex, OnceLock};

static LOG: OnceLock<Arc<Mutex<Vec<u8>>>> = OnceLock::new();

/// The lines that a failed test prints.
const SHOWN: usize = 200;

struct Sink(Arc<Mutex<Vec<u8>>>);

impl Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        if let Ok(mut v) = self.0.lock() {
            v.extend_from_slice(buf);
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// Starts capturing the log of every thread of this test process. Safe to call many times.
/// A panic prints the last lines, so that a failure that shows only once has its cause.
pub fn capture() {
    LOG.get_or_init(|| {
        let buf = Arc::new(Mutex::new(Vec::new()));
        let sink = Arc::clone(&buf);
        let _ = tracing_subscriber::fmt()
            .with_ansi(false)
            .with_max_level(tracing::Level::INFO)
            .with_writer(move || Sink(Arc::clone(&sink)))
            .try_init();
        let previous = std::panic::take_hook();
        std::panic::set_hook(Box::new(move |info| {
            previous(info);
            tail();
        }));
        buf
    });
}

#[allow(clippy::print_stderr, reason = "the output of a failed test")]
fn tail() {
    let lines = lines();
    let from = lines.len().saturating_sub(SHOWN);
    for line in lines.iter().skip(from) {
        eprintln!("log: {line}");
    }
}

/// The lines captured so far.
pub fn lines() -> Vec<String> {
    let text = LOG
        .get()
        .and_then(|b| {
            b.lock()
                .ok()
                .map(|v| String::from_utf8_lossy(&v).into_owned())
        })
        .unwrap_or_default();
    text.lines().map(str::to_owned).collect()
}

/// Whether some line holds every one of the parts.
pub fn has_line(parts: &[&str]) -> bool {
    has_line_since(0, parts)
}

/// Whether some line after the first `from` holds every one of the parts.
pub fn has_line_since(from: usize, parts: &[&str]) -> bool {
    lines()
        .iter()
        .skip(from)
        .any(|l| parts.iter().all(|p| l.contains(p)))
}
