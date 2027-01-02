//! No thread that logs waits for an output, and what is dropped is counted.

use std::sync::mpsc::{Receiver, channel};

use tracing_subscriber::layer::SubscriberExt as _;

use super::*;
use crate::instance::logging::levels::tests::Sink;

/// A log thread that writes to `sink`.
pub(in crate::instance::logging) fn log_to(sink: Sink, ansi: bool) -> (Enqueue, Arc<Queue>) {
    let queue = Arc::new(Queue::new(ROOM, LIMIT));
    let layer = thread(Arc::clone(&queue), vec![to_sink(sink, ansi)], false).unwrap();
    (layer, queue)
}

fn to_sink(mut sink: Sink, ansi: bool) -> Output {
    Output {
        ansi,
        write: Box::new(move |line| {
            let _ = io::Write::write_all(&mut sink, line);
        }),
    }
}

/// An output that takes nothing until `open` says so.
fn blocked(sink: Sink, open: Receiver<()>) -> Output {
    let mut inner = to_sink(sink, false);
    Output {
        ansi: false,
        write: Box::new(move |line| {
            let _ = open.recv();
            (inner.write)(line);
        }),
    }
}

/// Logs through a queue of `room` bytes whose output takes nothing until `log`
/// returns, which it therefore does only if no line of it waits.
fn while_blocked(room: usize, log: impl FnOnce()) -> String {
    let (sink, (open, opened)) = (Sink::default(), channel());
    let queue = Arc::new(Queue::new(room, LIMIT));
    let output = blocked(sink.clone(), opened);
    let layer = thread(Arc::clone(&queue), vec![output], false).unwrap();
    tracing::subscriber::with_default(tracing_subscriber::registry().with(layer), log);
    assert!(
        !queue.flush(Duration::from_millis(50)),
        "nothing is written"
    );
    drop(open);
    assert!(queue.flush(Duration::from_mins(1)));
    sink.text()
}

#[test]
fn a_thread_that_logs_does_not_wait_and_dropped_lines_are_counted() {
    let text = while_blocked(2048, || {
        for n in 0..100 {
            tracing::info!(target: "t", { minecraft.operation.done = n }, "many");
        }
        tracing::warn!(target: "t", "a warning");
        tracing::error!(target: "t", "an error");
    });
    let many = text.matches("msg=many").count();
    assert!(many > 0 && many < 100, "{text}");
    let said = format!("minecraft.operation.dropped={}", 100 - many);
    assert!(text.contains("log lines were dropped"), "{text}");
    assert!(text.contains(&said), "{said}: {text}");
    assert!(
        text.contains("a warning") && text.contains("an error"),
        "{text}"
    );
}

#[test]
fn an_output_gets_no_line_before_it_is_cleaned() {
    redact::protect("planted-in-the-queue");
    let text = while_blocked(ROOM, || {
        tracing::info!(target: "t", { user.name = "planted-in-the-queue" }, "203.0.113.7");
    });
    assert!(text.contains("user.name=<redacted>"), "{text}");
    assert!(text.contains("msg=<ip>"), "{text}");
}

#[test]
fn each_form_is_made_once_and_goes_to_every_output_of_its_kind() {
    let (a, b, painted) = (Sink::default(), Sink::default(), Sink::default());
    let mut outputs = [
        to_sink(a.clone(), false),
        to_sink(painted.clone(), true),
        to_sink(b.clone(), false),
    ];
    let record = Record::own(tracing::Level::INFO, "m", "minecraft.operation.done", 1);
    write(&record, &mut outputs, false);
    assert_eq!(a.text(), record.line(false));
    assert_eq!(b.text(), a.text());
    assert_eq!(painted.text(), record.line(true));
}
