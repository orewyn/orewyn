use std::sync::Arc;

use super::*;

/// An output that keeps what is written.
#[derive(Clone, Default)]
struct Sink(Arc<Mutex<Vec<u8>>>);

impl std::io::Write for Sink {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let mut all = self.0.lock().unwrap_or_else(PoisonError::into_inner);
        all.extend_from_slice(buf);
        Ok(buf.len())
    }

    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

fn written(write: impl FnOnce()) -> String {
    let sink = Sink::default();
    let to = sink.clone();
    let subscriber = tracing_subscriber::fmt()
        .with_ansi(false)
        .with_writer(move || to.clone())
        .finish();
    tracing::subscriber::with_default(subscriber, write);
    let bytes = sink.0.lock().unwrap_or_else(PoisonError::into_inner);
    String::from_utf8_lossy(&bytes).into_owned()
}

#[test]
fn a_long_message_is_cut_at_a_character() {
    // A byte, then characters of two, so the limit falls inside one.
    let long = format!("a{}", "é".repeat(MESSAGE_BYTES));
    let printed = written(|| line("t:long", 2, &long));
    assert!(printed.contains("é [cut]"), "{printed}");
    assert!(printed.len() < MESSAGE_BYTES + 200, "{}", printed.len());
}

#[test]
fn a_plugin_that_floods_the_log_is_cut_off_for_that_level_only() {
    let log = written(|| {
        for _ in 0..LINES + 50 {
            line("t:flood", 2, "flood-line");
        }
        line("t:flood", 3, "still-warns");
        line("t:other", 2, "other-plugin");
    });
    let lines = log.matches("flood-line").count();
    assert_eq!(lines, usize::try_from(LINES).unwrap_or(0));
    assert_eq!(log.matches("too many log lines").count(), 1, "{log}");
    assert!(
        log.contains("still-warns") && log.contains("other-plugin"),
        "{log}"
    );
}
